//! Browser WebSocket callbacks with a bounded Rust mailbox and send budget.

use std::{cell::RefCell, rc::Rc};

use js_sys::{ArrayBuffer, Uint8Array};
use tbg_world_protocol::{ClientMsg, Hello, MAX_SNAPSHOT_FRAME};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{BinaryType, CloseEvent, Event as BrowserEvent, MessageEvent, WebSocket};
use web_time::Instant;

use super::{
    CloseCause, Event, HANDSHAKE_TIMEOUT, SendError, TransportError, WRITE_TIMEOUT,
    active_envelope, browser_inbox::BrowserInbox, initial_envelope,
};

const QUEUED_BYTES: u32 = 4 * 1024;

pub(crate) struct Connection {
    current: BrowserSocket,
    // Taken before the first send. An unsent credential may be used for one fresh upgrade.
    unsent_hello: Rc<RefCell<Option<Vec<u8>>>>,
    retry_endpoint: Option<String>,
}

struct BrowserSocket {
    socket: WebSocket,
    inbox: Rc<RefCell<BrowserInbox>>,
    deadline: Instant,
    pressure: Option<Pressure>,
    _on_open: Closure<dyn FnMut(BrowserEvent)>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_close: Closure<dyn FnMut(CloseEvent)>,
}

struct Pressure {
    since: Instant,
    bytes: u32,
}

impl Connection {
    pub(crate) fn open(endpoint: &str, hello: Hello) -> Result<Self, TransportError> {
        let unsent_hello = Rc::new(RefCell::new(Some(initial_envelope(endpoint, hello)?)));
        Ok(Self {
            current: BrowserSocket::open(endpoint, &unsent_hello)?,
            unsent_hello,
            retry_endpoint: Some(endpoint.to_owned()),
        })
    }
    pub(crate) fn try_send(&mut self, message: &ClientMsg) -> Result<(), SendError> {
        self.current.try_send(message)
    }
    pub(crate) fn poll(&mut self) -> Option<(Event, Instant)> {
        let (event, at) = self.current.poll()?;
        if matches!(event, Event::Closed(CloseCause::TimedOut))
            && self.unsent_hello.borrow().is_some()
            && let Some(endpoint) = self.retry_endpoint.take()
        {
            match BrowserSocket::open(&endpoint, &self.unsent_hello) {
                Ok(socket) => {
                    self.current = socket;
                    return None;
                }
                Err(_) => return Some((Event::Closed(CloseCause::Unavailable), at)),
            }
        }
        if matches!(event, Event::Message(_)) {
            self.retry_endpoint = None;
        }
        Some((event, at))
    }
}

impl BrowserSocket {
    fn open(
        endpoint: &str,
        unsent_hello: &Rc<RefCell<Option<Vec<u8>>>>,
    ) -> Result<Self, TransportError> {
        let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
        let socket = WebSocket::new(endpoint).map_err(|_| TransportError::Unavailable)?;
        socket.set_binary_type(BinaryType::Arraybuffer);
        let inbox = Rc::new(RefCell::new(BrowserInbox::default()));
        let on_open = hello_callback(&socket, &inbox, Rc::clone(unsent_hello), deadline);
        let on_message = message_callback(&socket, &inbox);
        let on_close = {
            let inbox = Rc::clone(&inbox);
            let unsent_hello = Rc::clone(unsent_hello);
            Closure::<dyn FnMut(CloseEvent)>::own_aborting(move |event: CloseEvent| {
                // A server-side handshake expiry closes with 1008. With an unsent HELLO
                // and an elapsed deadline the peer has never seen an authentication request.
                let cause = if event.code() == 1008
                    && unsent_hello.borrow().is_some()
                    && Instant::now() >= deadline
                {
                    CloseCause::TimedOut
                } else {
                    CloseCause::from_code(event.code())
                };
                inbox.borrow_mut().queue.finish(cause);
            })
        };
        socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));
        Ok(Self {
            socket,
            inbox,
            deadline,
            pressure: None,
            _on_open: on_open,
            _on_message: on_message,
            _on_close: on_close,
        })
    }

    pub(crate) fn try_send(&mut self, message: &ClientMsg) -> Result<(), SendError> {
        self.inbox.borrow().queue.can_send()?;
        if self.socket.ready_state() != WebSocket::OPEN {
            return Err(SendError::Closed);
        }
        let bytes = active_envelope(message)?;
        if self.projected_bytes(bytes.len() as u32) > QUEUED_BYTES {
            self.pressure
                .get_or_insert(Pressure {
                    since: Instant::now(),
                    bytes: bytes.len() as u32,
                })
                .bytes = bytes.len() as u32;
            return Err(SendError::Busy);
        }
        self.pressure = None;
        self.socket.send_with_u8_array(&bytes).map_err(|_| {
            finish(&self.socket, &self.inbox, CloseCause::Unavailable);
            SendError::Closed
        })
    }

    pub(crate) fn poll(&mut self) -> Option<(Event, Instant)> {
        self.check_deadlines();
        self.inbox.borrow_mut().poll()
    }

    fn projected_bytes(&self, length: u32) -> u32 {
        self.socket.buffered_amount().saturating_add(length)
    }

    fn check_deadlines(&mut self) {
        let now = Instant::now();
        let inbox = self.inbox.borrow();
        if inbox.queue.ended.is_some() {
            return;
        }
        let pending_welcome = !inbox.queue.welcomed;
        drop(inbox);
        if pending_welcome && now >= self.deadline {
            finish(&self.socket, &self.inbox, CloseCause::TimedOut);
        }
        if let Some(blocked) = &self.pressure {
            if self.projected_bytes(blocked.bytes) <= QUEUED_BYTES {
                self.pressure = None;
            } else if now.duration_since(blocked.since) >= WRITE_TIMEOUT {
                finish(&self.socket, &self.inbox, CloseCause::TimedOut);
            }
        }
    }
}

impl Drop for BrowserSocket {
    fn drop(&mut self) {
        self.socket.set_onopen(None);
        self.socket.set_onmessage(None);
        self.socket.set_onclose(None);
        let _ = self.socket.close();
    }
}

fn hello_callback(
    socket: &WebSocket,
    inbox: &Rc<RefCell<BrowserInbox>>,
    unsent_hello: Rc<RefCell<Option<Vec<u8>>>>,
    deadline: Instant,
) -> Closure<dyn FnMut(BrowserEvent)> {
    let socket = socket.clone();
    let inbox = Rc::clone(inbox);
    Closure::<dyn FnMut(BrowserEvent)>::own_aborting(move |_| {
        if Instant::now() >= deadline {
            finish(&socket, &inbox, CloseCause::TimedOut);
            return;
        }
        // Consume before send, including a synchronous browser error. A failure after
        // handing off the credential can never trigger an automatic replay.
        if let Some(bytes) = unsent_hello.borrow_mut().take()
            && socket.send_with_u8_array(&bytes).is_err()
        {
            finish(&socket, &inbox, CloseCause::Unavailable);
        }
    })
}

fn message_callback(
    socket: &WebSocket,
    inbox: &Rc<RefCell<BrowserInbox>>,
) -> Closure<dyn FnMut(MessageEvent)> {
    let socket = socket.clone();
    let inbox = Rc::clone(inbox);
    Closure::<dyn FnMut(MessageEvent)>::own_aborting(move |event: MessageEvent| {
        let received_at = Instant::now();
        let Ok(buffer) = event.data().dyn_into::<ArrayBuffer>() else {
            finish(&socket, &inbox, CloseCause::Protocol);
            return;
        };
        // C008-I01: the browser owns the original message. Enforce the
        // Rust-side limit before copying any bytes into WebAssembly.
        let size = buffer.byte_length() as usize;
        if size > MAX_SNAPSHOT_FRAME {
            finish(&socket, &inbox, CloseCause::Protocol);
            return;
        }
        let mut bytes = vec![0; size];
        Uint8Array::new(&buffer).copy_to(&mut bytes);
        let received = inbox.borrow_mut().receive(&bytes, received_at);
        if let Err(reason) = received {
            finish(&socket, &inbox, reason);
        }
    })
}

fn finish(socket: &WebSocket, inbox: &Rc<RefCell<BrowserInbox>>, reason: CloseCause) {
    inbox.borrow_mut().queue.finish(reason);
    let _ = socket.close();
}
