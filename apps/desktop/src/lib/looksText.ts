// yjs'i çekmeden dosya metin mi diye bakabilelim diye ayrı dosyada duruyor
/** Metin dosyası mı (birlikte düzenlemeye uygun olabilir mi) — kesin karar Rust'ta. */
export function looksText(name: string): boolean {
  const ext = name.toLowerCase().split(".").pop() ?? "";
  if (!name.includes(".")) return true;
  return [
    "txt", "md", "markdown", "csv", "tsv", "json", "jsonc", "yaml", "yml", "toml", "ini", "cfg", "conf", "xml", "html", "htm", "css", "scss",
    "js", "mjs", "cjs", "ts", "tsx", "jsx", "svelte", "vue", "rs", "py", "go", "java", "kt", "c", "h", "cpp", "hpp", "cs", "php", "rb", "lua",
    "sh", "ps1", "bat", "cmd", "sql", "log", "tex", "srt", "env", "gitignore", "rustsyncignore", "gd", "shader", "glsl", "hlsl",
  ].includes(ext);
}
