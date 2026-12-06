"use strict";
const words = {
  en: {
    publicName:"Public name",playerId:"Player ID",playerIdHint:"Suggested from your name. Use 3–24 letters, numbers, hyphens or underscores.",player_id_taken:"This player ID is already in use. Choose another.",invalid_display_name:"Enter a public name of 2–32 characters.",invalid_player_id:"Enter a player ID of 3–24 characters starting with a letter or number.",
    reveal:"Show key",hidekey:"Hide key",copykey:"Copy key",copied:"Key copied.",pick:"Choose your character",outpost:"Explorer Outpost",localkey:"New accounts in this world use a personal key.",loadRoster:"Loading characters…",retry:"Load characters again",signup:"Create a new account",
    login:"Explorer account",register:"Create an account",forgot:"Recover access",verify:"Verify your email",reset:"Set a new password",home:"Expedition ready",key_register:"Create your account",key_rotate:"Replace your key",key_revoke:"Revoke your key",
    email:"Email",password:"Password",newpass:"Password · at least 12 characters",key:"Personal key",shown:"Save this private key now. You will need it to return.",saved:"I saved my key",keylogin:"Sign in with a key",signin:"Sign in",new:"Create account",recover:"Forgot password",back:"Back to sign in",send:"Send email",confirm:"Confirm",keynew:"Generate a key instead",wait:"Working…",accepted:"If this address is eligible, an email will arrive with the next step.",done:"Complete. You can now sign in.",rate:"Too many attempts. Try again later.",denied:"These credentials could not be accepted.",invalid:"Check the fields and try again.",unavailable:"This service is unavailable. Try again later.",choose:"Character",save:"Save appearance",applied:"Appearance saved.",custom:"This explorer has a custom look made in the game launcher. It is permanent.",file:"Download game session",drop:"Drag the downloaded .token file into the game launcher, or choose it in the web client.",rotate:"Replace personal key",revoke:"Revoke personal key",risk:"Revoking this key ends access to this key-only account.",out:"Sign out",scout:"Adventurer",soldier:"Soldier",explorer:"Explorer",verifybutton:"Verify",confirming:"Confirming your email…",confirmed:"Email confirmed. Return to the TBG Origins app and sign in with your email and password.",linkexpired:"This link has expired or was already used. If you cannot sign in yet, create your account again.",resetbutton:"Save password",account:"Account",ek:"Personal key",regbutton:"Register",usekey:"Use my saved key",mailtab:"Email and password"
  },
  pt: {
    publicName:"Nome público",playerId:"ID de jogador",playerIdHint:"Sugestão baseada no seu nome. Use de 3 a 24 letras, números, hífens ou sublinhados.",player_id_taken:"Esse ID de jogador já está em uso. Escolha outro.",invalid_display_name:"Digite um nome público de 2 a 32 caracteres.",invalid_player_id:"Digite um ID de 3 a 24 caracteres começando com letra ou número.",
    reveal:"Mostrar chave",hidekey:"Ocultar chave",copykey:"Copiar chave",copied:"Chave copiada.",pick:"Escolha seu personagem",outpost:"Posto do Explorador",localkey:"As novas contas deste mundo usam uma chave pessoal.",loadRoster:"Carregando personagens…",retry:"Carregar os personagens novamente",signup:"Criar nova conta",
    login:"Conta do explorador",register:"Criar uma conta",forgot:"Recuperar acesso",verify:"Verificar seu e-mail",reset:"Criar nova senha",home:"Tudo pronto para a expedição",key_register:"Crie sua conta",key_rotate:"Substituir sua chave",key_revoke:"Revogar sua chave",
    email:"E-mail",password:"Senha",newpass:"Senha · pelo menos 12 caracteres",key:"Chave pessoal",shown:"Guarde esta chave privada agora. Você precisará dela para voltar.",saved:"Guardei minha chave",keylogin:"Entrar com chave",signin:"Entrar",new:"Criar conta",recover:"Esqueci minha senha",back:"Voltar para entrar",send:"Enviar e-mail",confirm:"Confirmar",keynew:"Gerar chave pessoal",wait:"Aguarde…",accepted:"Se este endereço puder receber a mensagem, chegará um e-mail com o próximo passo.",done:"Concluído. Você já pode entrar.",rate:"Muitas tentativas. Tente novamente mais tarde.",denied:"As credenciais não foram aceitas.",invalid:"Confira os campos e tente de novo.",unavailable:"Serviço indisponível. Tente novamente mais tarde.",choose:"Personagem",save:"Salvar aparência",applied:"Aparência salva.",custom:"Este explorador tem uma aparência personalizada, criada no lançador do jogo. Ela é permanente.",file:"Baixar sessão de jogo",drop:"Arraste o arquivo .token baixado para o inicializador do jogo ou selecione-o no cliente web.",rotate:"Substituir chave pessoal",revoke:"Revogar chave pessoal",risk:"Revogar a chave encerra o acesso a esta conta criada por chave.",out:"Sair",scout:"Aventureira",soldier:"Soldado",explorer:"Explorador",verifybutton:"Verificar",confirming:"Confirmando seu e-mail…",confirmed:"E-mail confirmado! Volte ao aplicativo TBG Origins e entre com seu e-mail e senha.",linkexpired:"Este link expirou ou já foi usado. Se ainda não conseguir entrar, crie sua conta novamente.",resetbutton:"Salvar senha",account:"Conta",ek:"Chave pessoal",regbutton:"Cadastrar",usekey:"Usar minha chave",mailtab:"E-mail e senha"
  }
};
const byId = id => document.getElementById(id);
const language = byId("language");
language.value = navigator.language.toLowerCase().startsWith("pt") ? "pt" : "en";
const t = name => words[language.value][name];
const form = byId("form");
const tokenPattern = /^[0-9a-f]{64}$/;
const fragment = new URLSearchParams(location.hash.slice(1));
const firstVisit = new URLSearchParams(location.search).get("signup") === "1";
let roster = [], mailAvailable = null, chosen = "human_base", rosterFailed = false;
let action = firstVisit ? "key_register" : "login", proof = "", freshKey = "", session = null, keyMode = false, busy = false;
let publicName = "", playerId = "", customPlayerId = false;
const accountErrors = ["invalid", "rate", "denied", "player_id_taken", "invalid_display_name", "invalid_player_id"];
// A verification link confirms by itself: opening it proves the mailbox, and the password
// chosen at sign-up stays the account's. Only a reset link asks for a new password.
let confirmToken = tokenPattern.test(fragment.get("verify") || "") ? fragment.get("verify") : "";
if (tokenPattern.test(fragment.get("reset") || "")) {
  action = "reset"; proof = fragment.get("reset");
}
if (action === "key_register") freshKey = key();
if (location.hash) history.replaceState(null, "", location.pathname);
function key() {
  return Array.from(crypto.getRandomValues(new Uint8Array(32)), byte => byte.toString(16).padStart(2,"0")).join("");
}
function switchTo(next) {
  if (busy) return;
  action = next;
  freshKey = ["key_register","key_rotate"].includes(action) ? key() : "";
  render();
}
function button(parent,name,callback,active) {
  const el = document.createElement("button");
  el.type = "button"; el.textContent = t(name); el.onclick = callback;
  if (typeof active === "boolean") el.setAttribute("aria-pressed", String(active));
  el.disabled = busy; parent.append(el); return el;
}
function field(name,label,type,autocomplete) {
  const title = document.createElement("label"), input = document.createElement("input");
  title.htmlFor = name; title.textContent = t(label);
  input.id = name; input.name = name; input.type = type; input.required = true;
  input.autocomplete = autocomplete; byId("fields").append(title,input); return input;
}
function suggestedPlayerId(name) {
  const slug = name.normalize("NFD").toLowerCase().replace(/\p{M}/gu, "")
    .replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 24).replace(/-$/g, "");
  if (!slug) return "explorador";
  return slug.length < 3 ? "explorador-" + slug : slug;
}
function identityFields(fields) {
  const name = field("display_name", "publicName", "text", "nickname");
  name.maxLength = 64;
  name.value = publicName;
  const id = field("player_id", "playerId", "text", "off");
  id.maxLength = 24;
  id.value = playerId;
  id.autocapitalize = "none";
  id.spellcheck = false;
  const hint = document.createElement("p");
  hint.id = "player-id-hint";
  hint.className = "hint";
  hint.textContent = t("playerIdHint");
  id.setAttribute("aria-describedby", hint.id);
  fields.append(hint);
  name.oninput = () => {
    publicName = name.value;
    if (!customPlayerId) id.value = playerId = publicName.trim() ? suggestedPlayerId(publicName) : "";
  };
  id.oninput = () => { playerId = id.value; customPlayerId = true; };
}
function presentCharacter(showDossier) {
  const role = roster.find(look => look.id === chosen);
  const locale = language.value === "pt" ? "pt-BR" : "en-US";
  byId("outpost").textContent = t("outpost");
  byId("portrait").src = showDossier && role ? "portraits/" + role.id : "portrait.png";
  byId("hero-name").hidden = byId("hero-description").hidden = !(showDossier && role);
  if (role && showDossier) {
    byId("hero-name").textContent = role.name[locale];
    byId("hero-description").textContent = role.description[locale];
  }
}
function characterCards(fields) {
  const list = document.createElement("fieldset");
  list.className = "character-picker";
  const legend = document.createElement("legend");
  legend.textContent = t("pick"); list.append(legend);
  const cards = document.createElement("div"); cards.className = "character-cards";
  const locale = language.value === "pt" ? "pt-BR" : "en-US";
  for (const role of roster) {
    const card = document.createElement("label"), image = document.createElement("img");
    const input = document.createElement("input"), name = document.createElement("span");
    input.type = "radio"; input.name = "appearance"; input.value = role.id;
    input.checked = role.id === chosen; input.required = true;
    image.src = "portraits/" + role.id; image.alt = ""; image.width = 224; image.height = 256;
    name.textContent = role.name[locale];
    input.onchange = () => { chosen = role.id; presentCharacter(true); };
    card.append(input,image,name); cards.append(card);
  }
  list.append(cards); fields.append(list);
}
async function loadOptions() {
  try {
    const response = await fetch("options", {cache:"no-store",credentials:"omit"});
    if (!response.ok) throw new Error();
    const data = await response.json();
    if (!Array.isArray(data.appearances) || !data.appearances.length) throw new Error();
    roster = data.appearances; mailAvailable = data.mail_available; rosterFailed = false;
    if (action === "login" && !mailAvailable) action = "key_login";
    if (firstVisit && action === "key_register" && mailAvailable) { action = "register"; freshKey = ""; }
  } catch { rosterFailed = true; }
  render();
}
function render() {
  document.documentElement.lang = language.value === "pt" ? "pt-BR" : "en";
  const tabs = byId("tabs"), actions = byId("actions"), fields = byId("fields"), submit = byId("submit");
  tabs.replaceChildren(); actions.replaceChildren(); fields.replaceChildren(); byId("status").textContent = "";
  // ADR-0047: a custom look replaces the preset roster for good, so it offers no picker.
  const custom = action === "home" && session?.custom_look === true;
  const picker = ["register","key_register","home"].includes(action) && !custom;
  document.body.classList.toggle("with-roster",picker);
  presentCharacter(picker);
  const note=byId("signup-note");
  note.textContent=t("localkey");
  note.hidden=mailAvailable!==false || !["key_register","login","key_login"].includes(action);
  byId("title").textContent = t(action === "key_login" ? "keylogin" : action);
  if (action === "login" || action === "key_login") {
    for (const [label,next] of [["mailtab","login"],["ek","key_login"]]) button(tabs,label,()=>switchTo(next),next===action);
    button(actions,"signup",()=>switchTo(mailAvailable ? "register" : "key_register")); if(mailAvailable) button(actions,"recover",()=>switchTo("forgot"));
  } else if (!session) {
    button(actions,"back",()=>switchTo("login"));
  }
  if (picker) {
    characterCards(fields);
    if (!roster.length) {
      byId("status").textContent = t(rosterFailed?"unavailable":"loadRoster");
      if (rosterFailed) button(actions,"retry",loadOptions);
    }
  }
  if (["register", "key_register"].includes(action)) identityFields(fields);
  if (["register","login","forgot"].includes(action)) field("email","email","email","email").maxLength=254;
  if (["register","login","verify","reset"].includes(action)) {
    const isNew = ["register","reset"].includes(action);
    const password = field("password",isNew?"newpass":"password","password",isNew?"new-password":"current-password");
    password.minLength=12; password.maxLength=128;
  }
  if (action === "register") button(actions,"keynew",()=>switchTo("key_register"));
  if (action === "key_register" && mailAvailable) button(actions,"mailtab",()=>switchTo("register"));
  if (action === "key_login") {
    const input=field("key","key","password","off"); input.minLength=64; input.maxLength=64; input.pattern="[0-9a-f]{64}";
  }
  if (freshKey) {
    const input=field("generated","shown","password","off"); input.readOnly = true; input.value=freshKey;
    const tools=document.createElement("div"); tools.className="key-tools"; fields.append(tools);
    const reveal=button(tools,"reveal",()=>{
      input.type=input.type==="password"?"text":"password";
      reveal.textContent=t(input.type==="password"?"reveal":"hidekey");
    });
    button(tools,"copykey",async()=>{
      try { await navigator.clipboard.writeText(input.value); byId("status").textContent=t("copied"); }
      catch { input.type="text"; reveal.textContent=t("hidekey"); input.select(); }
    });
    const saved=field("saved","saved","checkbox","off"), label=saved.previousElementSibling;
    label.className="key-confirm"; label.prepend(saved);
  }
  if (action === "key_revoke") {
    const message=document.createElement("p"); message.textContent=t("risk"); fields.append(message);
    button(actions,"back",()=>switchTo("home"));
  }
  if (custom) {
    const note=document.createElement("p"); note.textContent=t("custom"); fields.append(note);
  }
  if (action === "home") {
    button(actions,"file",downloadSession);
    if (keyMode) {
      button(actions,"rotate",()=>switchTo("key_rotate")); button(actions,"revoke",()=>switchTo("key_revoke"));
    }
    button(actions,"out",()=>submitRequest({action:"logout",session:session.session}));
  } else if (session && action === "key_rotate") {
    button(actions,"back",()=>switchTo("home"));
  }
  const verbs={login:"signin",key_login:"signin",register:"regbutton",key_register:"new",forgot:"send",verify:"verifybutton",reset:"resetbutton",home:"save"};
  submit.textContent=t(verbs[action] || "confirm"); submit.disabled=busy || (picker && !roster.length);
  submit.hidden=custom;
}
function downloadSession() {
  if (!session) return;
  const url=URL.createObjectURL(new Blob([session.session+"\n"],{type:"application/octet-stream"}));
  const link=document.createElement("a"); link.href=url; link.download="tbg-session.token"; link.click();
  setTimeout(()=>URL.revokeObjectURL(url),500); byId("status").textContent=t("drop");
}
async function submitRequest(request) {
  if (busy) return;
  busy=true; form.inert=true; byId("actions").inert=true; byId("tabs").inert=true; language.disabled=true;
  byId("status").textContent=t("wait");
  let focusField;
  try {
    const response=await fetch("api",{method:"POST",headers:{"Content-Type":"application/json"},credentials:"omit",cache:"no-store",body:JSON.stringify(request)});
    if (!response.ok) {
      const problem=await response.json().catch(()=>({})); throw new Error(accountErrors.includes(problem.error)?problem.error:"unavailable");
    }
    let message="";
    if (["login","key_login","key_register"].includes(request.action)) {
      const reply=await response.json();
      if (!tokenPattern.test(reply.session)) throw new Error("unavailable");
      session=reply; chosen=reply.appearance; keyMode=request.action!=="login"; action="home"; message="drop";
    } else if (request.action==="appearance") {
      session.appearance=request.appearance; message="applied";
    } else {
      if (["logout","key_rotate","key_revoke","reset","verify"].includes(request.action)) {session=null;proof="";}
      action="login"; message=["register","forgot"].includes(request.action)?"accepted":"done";
    }
    if (["register", "key_register"].includes(request.action)) {
      publicName = playerId = "";
      customPlayerId = false;
    }
    freshKey=""; render(); byId("status").textContent=t(message);
  } catch (error) {
    byId("status").textContent=t(accountErrors.includes(error.message)?error.message:"unavailable");
    focusField = {player_id_taken:"player_id",invalid_player_id:"player_id",invalid_display_name:"display_name"}[error.message];
  } finally {
    busy=false; form.inert=false; byId("actions").inert=false; byId("tabs").inert=false; language.disabled=false;
    document.querySelectorAll("button").forEach(button=>button.disabled=false);
    if (focusField) byId(focusField)?.focus();
  }
}
form.onsubmit=event=>{
  event.preventDefault();
  const data=new FormData(form), payload={action};
  for (const name of ["email","password","key","appearance","display_name","player_id"]) if (data.has(name)) payload[name]=data.get(name);
  if (payload.password && (Array.from(payload.password).length<12 || new TextEncoder().encode(payload.password).length>128)) {byId("status").textContent=t("invalid");return;}
  if (proof && ["verify","reset"].includes(action)) payload.token=proof;
  if (freshKey) payload.key=freshKey;
  if (session) payload.session=session.session;
  if (action==="home" && session.custom_look===true) return;
  if (action==="home") {payload.action="appearance"; payload.character=session.character;}
  submitRequest(payload);
};
language.onchange=render;
window.addEventListener("pagehide",()=>{session=null;freshKey="";proof="";form.reset()});
async function confirmLink(token) {
  busy=true; render(); byId("status").textContent=t("confirming");
  let message="unavailable";
  try {
    const response=await fetch("api",{method:"POST",headers:{"Content-Type":"application/json"},credentials:"omit",cache:"no-store",body:JSON.stringify({action:"confirm",token})});
    if (response.ok) message="confirmed";
    else {
      const problem=await response.json().catch(()=>({}));
      message=problem.error==="rate"?"rate":problem.error==="unavailable"?"unavailable":"linkexpired";
    }
  } catch { message="unavailable"; }
  busy=false; action="login"; render(); byId("status").textContent=t(message);
}
render();
// Confirm after the options render, so their redraw cannot wipe the outcome.
loadOptions().then(()=>{ if (confirmToken) { const token=confirmToken; confirmToken=""; confirmLink(token); } });
