"use strict";
const words = {
  en: {
    login:"Explorer account",register:"Create an account",forgot:"Recover access",verify:"Verify your email",reset:"Set a new password",home:"Expedition ready",key_register:"Create a personal key",key_rotate:"Replace your key",key_revoke:"Revoke your key",
    email:"Email",password:"Password",newpass:"Password · at least 12 characters",key:"Personal key",shown:"Save this private key now. You will need it to return.",saved:"I saved my key",keylogin:"Sign in with a key",signin:"Sign in",new:"Create account",recover:"Forgot password",back:"Back to sign in",send:"Send email",confirm:"Confirm",keynew:"Generate a key instead",wait:"Working…",accepted:"If this address is eligible, an email will arrive with the next step.",done:"Complete. You can now sign in.",rate:"Too many attempts. Try again later.",denied:"These credentials could not be accepted.",invalid:"Check the fields and try again.",unavailable:"This service is unavailable. Try again later.",choose:"Character",save:"Save appearance",applied:"Appearance saved.",file:"Download game session",drop:"Drag the downloaded .token file into the game launcher, or choose it in the web client.",rotate:"Replace personal key",revoke:"Revoke personal key",risk:"Revoking this key ends access to this key-only account.",out:"Sign out",scout:"Adventurer",soldier:"Soldier",explorer:"Explorer",verifybutton:"Verify",resetbutton:"Save password",account:"Account",ek:"Personal key",regbutton:"Register",usekey:"Use my saved key",mailtab:"Email and password"
  },
  pt: {
    login:"Conta do explorador",register:"Criar uma conta",forgot:"Recuperar acesso",verify:"Verificar seu e-mail",reset:"Criar nova senha",home:"Tudo pronto para a expedição",key_register:"Criar chave pessoal",key_rotate:"Substituir sua chave",key_revoke:"Revogar sua chave",
    email:"E-mail",password:"Senha",newpass:"Senha · pelo menos 12 caracteres",key:"Chave pessoal",shown:"Guarde esta chave privada agora. Você precisará dela para voltar.",saved:"Guardei minha chave",keylogin:"Entrar com chave",signin:"Entrar",new:"Criar conta",recover:"Esqueci minha senha",back:"Voltar para entrar",send:"Enviar e-mail",confirm:"Confirmar",keynew:"Gerar chave pessoal",wait:"Aguarde…",accepted:"Se este endereço puder receber a mensagem, chegará um e-mail com o próximo passo.",done:"Concluído. Você já pode entrar.",rate:"Muitas tentativas. Tente novamente mais tarde.",denied:"As credenciais não foram aceitas.",invalid:"Confira os campos e tente de novo.",unavailable:"Serviço indisponível. Tente novamente mais tarde.",choose:"Personagem",save:"Salvar aparência",applied:"Aparência salva.",file:"Baixar sessão de jogo",drop:"Arraste o arquivo .token baixado para o inicializador do jogo ou selecione-o no cliente web.",rotate:"Substituir chave pessoal",revoke:"Revogar chave pessoal",risk:"Revogar a chave encerra o acesso a esta conta criada por chave.",out:"Sair",scout:"Aventureira",soldier:"Soldado",explorer:"Explorador",verifybutton:"Verificar",resetbutton:"Salvar senha",account:"Conta",ek:"Chave pessoal",regbutton:"Cadastrar",usekey:"Usar minha chave",mailtab:"E-mail e senha"
  }
};
const byId = id => document.getElementById(id);
const language = byId("language");
language.value = navigator.language.toLowerCase().startsWith("pt") ? "pt" : "en";
const t = name => words[language.value][name];
const form = byId("form");
const tokenPattern = /^[0-9a-f]{64}$/;
const fragment = new URLSearchParams(location.hash.slice(1));
let action = "login", proof = "", freshKey = "", session = null, keyMode = false, busy = false;
for (const mode of ["verify","reset"]) {
  if (tokenPattern.test(fragment.get(mode) || "")) {
    action = mode; proof = fragment.get(mode);
  }
}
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
  el.disabled = busy; parent.append(el);
}
function field(name,label,type,autocomplete) {
  const title = document.createElement("label"), input = document.createElement("input");
  title.htmlFor = name; title.textContent = t(label);
  input.id = name; input.name = name; input.type = type; input.required = true;
  input.autocomplete = autocomplete; byId("fields").append(title,input); return input;
}
function render() {
  document.documentElement.lang = language.value === "pt" ? "pt-BR" : "en";
  const tabs = byId("tabs"), actions = byId("actions"), fields = byId("fields"), submit = byId("submit");
  tabs.replaceChildren(); actions.replaceChildren(); fields.replaceChildren(); byId("status").textContent = "";
  byId("title").textContent = t(action === "key_login" ? "keylogin" : action);
  if (action === "login" || action === "key_login") {
    for (const [label,next] of [["mailtab","login"],["ek","key_login"]]) button(tabs,label,()=>switchTo(next),next===action);
    button(actions,"new",()=>switchTo("register")); button(actions,"recover",()=>switchTo("forgot"));
  } else if (!session) {
    button(actions,"back",()=>switchTo("login"));
  }
  if (["register","login","forgot"].includes(action)) field("email","email","email","email").maxLength=254;
  if (["register","login","verify","reset"].includes(action)) {
    const isNew = ["register","reset"].includes(action);
    const password = field("password",isNew?"newpass":"password","password",isNew?"new-password":"current-password");
    password.minLength=12; password.maxLength=128;
  }
  if (action === "register") button(actions,"keynew",()=>switchTo("key_register"));
  if (action === "key_login") {
    const input=field("key","key","password","off"); input.minLength=64; input.maxLength=64; input.pattern="[0-9a-f]{64}";
    button(actions,"keynew",()=>switchTo("key_register"));
  }
  if (freshKey) {
    const input=field("generated","shown","text","off"); input.readOnly = true; input.value=freshKey;
    const saved=field("saved","saved","checkbox","off"); saved.style.width="auto";
  }
  if (action === "key_revoke") {
    const message=document.createElement("p"); message.textContent=t("risk"); fields.append(message);
    button(actions,"back",()=>switchTo("home"));
  }
  if (action === "home") {
    const label=document.createElement("label"), choice=document.createElement("select");
    label.textContent=t("choose"); label.htmlFor="appearance"; choice.name="appearance"; choice.id="appearance";
    for (const [id,word] of [["human_base","explorer"],["frontier_soldier","soldier"],["relic_scout","scout"]]) {
      choice.add(new Option(t(word),id,false,id===session.appearance));
    }
    fields.append(label,choice);
    button(actions,"file",downloadSession);
    if (keyMode) {
      button(actions,"rotate",()=>switchTo("key_rotate")); button(actions,"revoke",()=>switchTo("key_revoke"));
    }
    button(actions,"out",()=>submitRequest({action:"logout",session:session.session}));
  } else if (session && action === "key_rotate") {
    button(actions,"back",()=>switchTo("home"));
  }
  const verbs={login:"signin",key_login:"signin",register:"regbutton",forgot:"send",verify:"verifybutton",reset:"resetbutton",home:"save"};
  submit.textContent=t(verbs[action] || "confirm"); submit.disabled=busy;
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
  try {
    const response=await fetch("api",{method:"POST",headers:{"Content-Type":"application/json"},credentials:"omit",cache:"no-store",body:JSON.stringify(request)});
    if (!response.ok) {
      const problem=await response.json().catch(()=>({})); throw new Error(["invalid","rate","denied"].includes(problem.error)?problem.error:"unavailable");
    }
    let message="";
    if (["login","key_login","key_register"].includes(request.action)) {
      const reply=await response.json();
      if (!tokenPattern.test(reply.session)) throw new Error("unavailable");
      session=reply; keyMode=request.action!=="login"; action="home"; message="drop";
    } else if (request.action==="appearance") {
      session.appearance=request.appearance; message="applied";
    } else {
      if (["logout","key_rotate","key_revoke","reset","verify"].includes(request.action)) {session=null;proof="";}
      action="login"; message=["register","forgot"].includes(request.action)?"accepted":"done";
    }
    freshKey=""; render(); byId("status").textContent=t(message);
  } catch (error) {
    byId("status").textContent=t(["invalid","rate","denied"].includes(error.message)?error.message:"unavailable");
  } finally {
    busy=false; form.inert=false; byId("actions").inert=false; byId("tabs").inert=false; language.disabled=false;
    document.querySelectorAll("button").forEach(button=>button.disabled=false);
  }
}
form.onsubmit=event=>{
  event.preventDefault();
  const data=new FormData(form), payload={action};
  for (const name of ["email","password","key","appearance"]) if (data.has(name)) payload[name]=data.get(name);
  if (payload.password && (Array.from(payload.password).length<12 || new TextEncoder().encode(payload.password).length>128)) {byId("status").textContent=t("invalid");return;}
  if (proof && ["verify","reset"].includes(action)) payload.token=proof;
  if (freshKey) payload.key=freshKey;
  if (session) payload.session=session.session;
  if (action==="home") {payload.action="appearance"; payload.character=session.character;}
  submitRequest(payload);
};
language.onchange=render;
window.addEventListener("pagehide",()=>{session=null;freshKey="";proof="";form.reset()});
render();
