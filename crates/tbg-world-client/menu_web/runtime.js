// The host owns one compiled module. Only the active portrait or game allocates a WASM instance.
const config = document.querySelector('meta[name="origins-runtime"]');
let compiled;
export const runtimeAvailable = !!config;

async function compile() {
  const wasm = new URL(config.content, document.baseURI);
  const preload = [...document.querySelectorAll('link[rel="preload"]')].find(link => link.href === wasm.href);
  const response = await fetch(wasm, {integrity:preload?.integrity || ""});
  if (!response.ok) throw new Error("Client download failed");
  if (response.headers.get("content-type")?.split(";")[0] === "application/wasm") {
    return WebAssembly.compileStreaming(response);
  }
  return WebAssembly.compile(await response.arrayBuffer());
}

export function compiledClient() {
  if (!compiled) compiled = compile().catch(error => {compiled = undefined; throw error;});
  return compiled;
}

export async function instantiate(producer = compiledClient) {
  const [bindings, module] = await Promise.all([import(new URL(config.dataset.js, document.baseURI)),producer()]);
  const wasm = await bindings.default({module_or_path:module});
  window.wasmBindings = bindings;
  window.dispatchEvent(new CustomEvent("TrunkApplicationStarted",{detail:{wasm}}));
  return bindings;
}
