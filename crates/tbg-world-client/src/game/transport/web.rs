//! Browser WebSocket callbacks with a bounded Rust mailbox and send budget.

use std::{cell::RefCell, rc::Rc};

use js_sys::{ArrayBuffer, Uint8Array};
use tbg_world_protocol::{ClientMsg, Hello, MAX_SNAPSHOT_FRAME};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{BinaryType, CloseEvent, Event as BrowserEvent, MessageEvent, WebSocket};
use web_time::Instant;

use super::{
    CloseCause, Event, HANDSHAKE_TIMEOUT, Inbox, SendError, TransportError, WRITE_TIMEOUT,
    active_envelope, initial_envelope,
};

const QUEUED_BYTES: u32 = 4 * 1024;

pub(crate) struct Connection {
    socket: WebSocket,
    inbox: Rc<RefCell<Inbox>>,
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
        let hello = initial_envelope(endpoint, hello)?;
        let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
        let socket = WebSocket::new(endpoint).map_err(|_| TransportError::Unavailable)?;
        socket.set_binary_type(BinaryType::Arraybuffer);
        let inbox = Rc::new(RefCell::new(Inbox::default()));
        let on_open = hello_callback(&socket, &inbox, hello, deadline);
        let on_message = message_callback(&socket, &inbox);
        let on_close = {
            let inbox = Rc::clone(&inbox);
            Closure::<dyn FnMut(CloseEvent)>::own_aborting(move |event: CloseEvent| {
                inbox
                    .borrow_mut()
                    .finish(CloseCause::from_code(event.code()));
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
        self.inbox.borrow().can_send()?;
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

    pub(crate) fn poll(&mut self) -> Option<Event> {
        self.check_deadlines();
        self.inbox.borrow_mut().poll()
    }

    fn projected_bytes(&self, length: u32) -> u32 {
        self.socket.buffered_amount().saturating_add(length)
    }

    fn check_deadlines(&mut self) {
        let now = Instant::now();
        let inbox = self.inbox.borrow();
        if inbox.ended.is_some() {
            return;
        }
        let pending_welcome = !inbox.welcomed;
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

impl Drop for Connection {
    fn drop(&mut self) {
        self.socket.set_onopen(None);
        self.socket.set_onmessage(None);
        self.socket.set_onclose(None);
        let _ = self.socket.close();
    }
}

fn hello_callback(
    socket: &WebSocket,
    inbox: &Rc<RefCell<Inbox>>,
    hello: Vec<u8>,
    deadline: Instant,
) -> Closure<dyn FnMut(BrowserEvent)> {
    let socket = socket.clone();
    let inbox = Rc::clone(inbox);
    let mut pending = Some(hello);
    Closure::<dyn FnMut(BrowserEvent)>::own_aborting(move |_| {
        let Some(bytes) = pending.take() else {
            return;
        };
        if Instant::now() >= deadline {
            finish(&socket, &inbox, CloseCause::TimedOut);
        } else if socket.send_with_u8_array(&bytes).is_err() {
            finish(&socket, &inbox, CloseCause::Unavailable);
        }
    })
}

fn message_callback(
    socket: &WebSocket,
    inbox: &Rc<RefCell<Inbox>>,
) -> Closure<dyn FnMut(MessageEvent)> {
    let socket = socket.clone();
    let inbox = Rc::clone(inbox);
    Closure::<dyn FnMut(MessageEvent)>::own_aborting(move |event: MessageEvent| {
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
        let received = inbox.borrow_mut().receive(&bytes);
        if let Err(reason) = received {
            finish(&socket, &inbox, reason);
        }
    })
}

fn finish(socket: &WebSocket, inbox: &Rc<RefCell<Inbox>>, reason: CloseCause) {
    inbox.borrow_mut().finish(reason);
    let _ = socket.close();
}
