// Browser account/session adapters for the shared menu artwork and Bevy portrait.
import {compiledClient, instantiate, runtimeAvailable} from "./runtime.js";
const $ = (id) => document.getElementById(id);
const portraitOnly = new URLSearchParams(location.search).has("menu-scene");
const words = {
  home:["Main menu","Menu principal"],world:["World • connection unverified","Mundo • conexão não verificada"],
  play:["Play online","Jogar online"],account:["Explorer account","Conta do explorador"],settings:["Settings","Configurações"],
  updates:["Check for updates","Verificar atualizações"],quit:["Quit","Sair"],version:["Version","Versão"],
  session:["Game session file","Arquivo de sessão do jogo"],connect:["Enter world","Entrar no mundo"],
  practice:["Offline practice","Treinamento offline"],back:["Back","Voltar"],serverPort:["Local server port","Porta do servidor local"],
  volume:["Master volume","Volume geral"],language:["Language   ·   English","Idioma   ·   Português"],
  on:["Sound   ·   On","Som   ·   Ligado"],off:["Sound   ·   Off","Som   ·   Desligado"],
  loading:["Loading game…","Carregando jogo…"],unsupported:["A desktop browser with WebGL2 is required.","Abra em um navegador desktop com WebGL2."],
  invalid:["Choose a valid game session file.","Escolha um arquivo de sessão do jogo válido."],
  failed:["The client could not start.","Não foi possível iniciar o cliente."],
  origin:["Open the client over HTTPS or use HTTP at 127.0.0.1.","Abra o cliente via HTTPS ou use HTTP em 127.0.0.1."],
  human_base:["Explorer","Explorador"],frontier_soldier:["Soldier","Soldado"],relic_scout:["Adventurer","Aventureira"],
};
const storageKey = "tbg_origins_settings";
function stored() {
  try { return JSON.parse(localStorage.getItem(storageKey)) || {}; }
  catch { return {}; }
}
function persist(change) {
  try { localStorage.setItem(storageKey, JSON.stringify({...stored(), ...change})); } catch { /* Storage can be unavailable. */ }
}
const appearance = () => {
  const selected = stored().appearance;
  return ["human_base","frontier_soldier","relic_scout"].includes(selected) ? selected : "human_base";
};
if (portraitOnly) {
  document.body.classList.add("scene-frame");
  $("stage").remove();
  $("tbg-origins").hidden = false;
  if (runtimeAvailable) {
    const owner = document.referrer && new URL(document.referrer).origin === location.origin ? parent : window;
    instantiate(owner.compileOriginsClient || compiledClient).then(bindings => {
      bindings.start_menu_portrait(appearance());
    }).catch(() => parent.postMessage("origins-portrait-unavailable", location.origin));
  }
} else {
  window.compileOriginsClient = compiledClient;
  const local = location.protocol === "http:" && location.hostname === "127.0.0.1";
  const hosted = location.protocol === "https:";
  const prefs = stored();
  let pt = prefs.language === "PtBr" || (prefs.language !== "EnUs" && navigator.language.toLowerCase().startsWith("pt"));
  let page = "home", status = "", version = "", ready = false, starting = false;
  let muted = !!prefs.muted, volume = Number.isFinite(prefs.master_volume) ? Math.max(0, Math.min(1,prefs.master_volume)) : .85;
  const translate = (key) => words[key][pt ? 1 : 0];
  const endpoint = () => hosted ? "wss://api.tupibg.com/ws" : "ws://127.0.0.1:" + $("port").valueAsNumber + "/ws";
  function render() {
    document.documentElement.lang = pt ? "pt-BR" : "en-US";
    document.querySelectorAll("[data-word]").forEach(e => e.textContent = translate(e.dataset.word));
    $("title").textContent = translate(page === "connect" ? "play" : page);
    $("home").hidden = page !== "home"; $("connect").hidden = page !== "connect"; $("settings").hidden = page !== "settings";
    $("stage").classList.toggle("detail", page !== "home");
    $("role").textContent = translate(appearance());
    $("version").textContent = version ? translate("version") + " " + version : "";
    $("language").textContent = pt ? "PT-BR" : "EN-US";
    $("settings-language").textContent = translate("language"); $("mute").textContent = translate(muted ? "off" : "on");
    $("volume").value = Math.round(volume * 100);
    $("language").hidden = page === "settings";
    $("status").textContent = status ? translate(status) : "";
    $("status").hidden = !status || (status === "loading" && page !== "connect");
    $("game-port").hidden = !local;
    $("endpoint").textContent = endpoint();
    $("account-link").href = local ? "http://127.0.0.1:" + $("port").valueAsNumber + "/account/" : "https://api.tupibg.com/account/";
  }
  function openPage(next) {
    page = next; showHint(null);
    if (!["unsupported","origin"].includes(status)) status = ready ? "" : "loading";
    render();
    const first = {home:"play",connect:"credential",settings:"settings-language"}[next];
    $(first).focus();
  }
  function mountPreview() {
    if (!window.WebGL2RenderingContext || $("portrait")) return;
    const frame = document.createElement("iframe");
    frame.id = "portrait"; frame.tabIndex = -1; frame.setAttribute("aria-hidden","true");
    const url = new URL(location.href); url.searchParams.set("menu-scene","1"); frame.src = url;
    $("stage").prepend(frame);
  }
  async function play(start) {
    if (starting) return;
    starting = true;
    status = "loading";
    render();
    $("launch").disabled = $("prototype").disabled = true;
    $("portrait")?.remove();
    try {
      const bindings = await instantiate();
      $("tbg-origins").hidden = false;
      $("stage").hidden = true;
      start(bindings);
      $("tbg-origins").focus();
    } catch {
      $("tbg-origins").hidden = true;
      $("stage").hidden = false;
      status = "failed"; render(); mountPreview();
    } finally {
      starting = false;
      $("launch").disabled = $("prototype").disabled = !ready;
    }
  }
  const hints = {
    play:["Enter the world with your explorer.  [Enter]","Entre no mundo com seu explorador.  [Enter]"],
    account:["Sign in, register or recover access.  [A]","Entre, crie sua conta ou recupere o acesso.  [A]"],
    updates:["Check the official client release before downloading.","Consulte a versão oficial do cliente antes de baixar."],
    quit:["Return to the Origins website.","Volte para o site do Origins."],
  };
  let hintTimer;
  function showHint(target) {
    clearTimeout(hintTimer); $("tip").textContent="";
    const key = target?.closest("#home .nav")?.querySelector("[data-word]")?.dataset.word;
    if (key && hints[key]) hintTimer = setTimeout(() => {$("tip").textContent = hints[key][pt?1:0];},450);
  }
  $("stage").addEventListener("pointerover",e=>showHint(e.target));
  $("stage").addEventListener("focusin",e=>showHint(e.target));
  $("stage").addEventListener("pointerleave",()=>showHint(document.activeElement));
  const clickSound = new Audio("assets/audio/sfx/ui/ui_bag_open_01.ogg");
  clickSound.preload = "none";
  $("stage").addEventListener("click",e => {
    if (muted || !e.target.closest("a,button")) return;
    clickSound.volume = volume * (Number.isFinite(prefs.sfx_volume) ? Math.max(0,Math.min(1,prefs.sfx_volume)) : .9) * .32;
    clickSound.currentTime = 0;
    clickSound.play().catch(() => {});
  });
  $("language").onclick = $("settings-language").onclick = () => {pt=!pt; persist({language:pt?"PtBr":"EnUs"}); render();};
  $("mute").onclick = () => {muted=!muted; persist({muted}); render();};
  $("volume").oninput = () => {volume=Number($("volume").value)/100; persist({master_volume:volume});};
  $("port").oninput = render;
  $("play").onclick = () => openPage("connect");
  $("preferences").onclick = () => openPage("settings");
  document.querySelectorAll(".back").forEach(b => b.onclick=() => openPage("home"));
  document.addEventListener("keydown", e => {
    if ($("stage").hidden) return;
    if (e.key === "Escape" && page !== "home") { e.preventDefault(); openPage("home"); }
    if (page !== "home") return;
    if (e.key.toLowerCase() === "a" && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault(); $("account-link").click(); return;
    }
    const controls = [...$("home").querySelectorAll("button,a"),$("language")];
    const index = controls.indexOf(document.activeElement);
    if (["ArrowUp","ArrowDown"].includes(e.key)) {
      e.preventDefault();
      controls[(index + (e.key === "ArrowUp" ? controls.length-1 : 1) + controls.length) % controls.length].focus();
    } else if (index < 0 && e.key === "Enter") {e.preventDefault(); openPage("connect");}
  });
  $("prototype").onclick = () => {if (ready) play(bindings => bindings.start_raptor_prototype());};
  $("connect").onsubmit = async (event) => {
    event.preventDefault();
    if (!ready || $("launch").disabled) return;
    $("launch").disabled = true;
    try {
      const file = $("credential").files[0];
      const token = file && file.size <= 66 ? (await file.text()).trim() : "";
      if (!/^[0-9a-f]{64}$/i.test(token) || (local && !$("port").reportValidity())) {status="invalid"; render(); return;}
      await play(bindings => bindings.start_game(endpoint(),token));
      if ($("stage").hidden) $("credential").value = "";
    } catch {status = "failed"; render();}
    finally {$("launch").disabled = !ready;}
  };
  window.addEventListener("storage", e => {
    if (e.key !== storageKey) return;
    $("portrait")?.contentWindow?.wasmBindings?.set_menu_appearance(appearance()); render();
  });
  $("stage").hidden = false;
  render();
  fetch("release-version").then(r=>r.ok ? r.text() : "").then(raw=>{
    if (/^\d+\.\d+\.\d+(?:[-+][\w.-]+)?$/.test(raw.trim())) {version=raw.trim();render();}
  }).catch(()=>{});
  if (!local && !hosted) {status="origin";render();}
  else if (!window.WebGL2RenderingContext) {status="unsupported";render();}
  else if (runtimeAvailable) {
    mountPreview();
    ready = true;
    $("launch").disabled = $("prototype").disabled = false;
    window.addEventListener("message",e => {
      if (e.origin === location.origin && e.source === $("portrait")?.contentWindow && e.data === "origins-portrait-unavailable") {
        $("portrait").remove();
      }
    });
  }
}
