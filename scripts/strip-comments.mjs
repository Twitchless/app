import { readFileSync, writeFileSync, readdirSync, statSync } from "node:fs";

const KEYWORDS = new Set([
  "return","typeof","instanceof","in","of","new","delete","void","throw","case","do","else","yield","await",
]);

function lastSig(s) {
  for (let i = s.length - 1; i >= 0; i--) {
    if (!/\s/.test(s[i])) return s[i];
  }
  return "";
}

function lastWord(s) {
  const m = s.match(/([A-Za-z0-9_$]+)\s*$/);
  return m ? m[1] : "";
}

function stripTs(src) {
  let out = "";
  let lineHasCode = false;
  let lineBuf = "";

  const push = (chunk) => {
    for (const ch of chunk) {
      lineBuf += ch;
      if (!/\s/.test(ch)) lineHasCode = true;
    }
  };
  const endLine = () => {
    if (lineHasCode || lineBuf.trim().length > 0) out += lineBuf.replace(/[ \t]+$/, "") + "\n";
    lineBuf = ""; lineHasCode = false;
  };

  let i = 0;
  const n = src.length;

  const regexAllowed = () => {
    const w = lastWord(lineBuf);
    if (w && KEYWORDS.has(w)) return true;
    const c = lastSig(lineBuf);
    if (c === "") return true;
    if (/[A-Za-z0-9_$)'"\]`.]/.test(c)) return false;
    return true;
  };

  while (i < n) {
    const c = src[i];
    const c2 = src[i + 1];

    if (c === "\n") { endLine(); i++; continue; }

    if (c === "/" && c2 === "/") {
      while (i < n && src[i] !== "\n") i++;
      continue;
    }
    if (c === "/" && c2 === "*") {
      const braceBefore = lastSig(lineBuf) === "{";
      let j = i + 2;
      while (j < n && !(src[j] === "*" && src[j + 1] === "/")) j++;
      j = Math.min(j + 2, n);
      i = j;
      if (braceBefore) {
        let k = i;
        while (k < n && /\s/.test(src[k]) && src[k] !== "\n") k++;
        if (src[k] === "}") {
          lineBuf = lineBuf.replace(/\{\s*$/, "");
          i = k + 1;
        }
      }
      continue;
    }
    if (c === '"' || c === "'") {
      const q = c;
      push(c); i++;
      while (i < n) {
        if (src[i] === "\\") { push(src[i] + (src[i + 1] ?? "")); i += 2; continue; }
        push(src[i]);
        if (src[i] === q) { i++; break; }
        i++;
      }
      continue;
    }
    if (c === "`") {
      push(c); i++;
      while (i < n) {
        if (src[i] === "\\") { push(src[i] + (src[i + 1] ?? "")); i += 2; continue; }
        if (src[i] === "$" && src[i + 1] === "{") {
          push("${"); i += 2;
          let d = 1;
          let sub = "";
          while (i < n && d > 0) {
            if (src[i] === "{") d++;
            else if (src[i] === "}") { d--; if (d === 0) break; }
            sub += src[i]; i++;
          }
          push(stripTs(sub).replace(/\n$/, ""));
          if (src[i] === "}") { push("}"); i++; }
          continue;
        }
        push(src[i]);
        if (src[i] === "`") { i++; break; }
        i++;
      }
      continue;
    }
    if (c === "/") {
      if (regexAllowed()) {
        push("/");
        i++;
        let inClass = false;
        let ok = false;
        while (i < n) {
          if (src[i] === "\\") { push(src[i] + (src[i + 1] ?? "")); i += 2; continue; }
          if (src[i] === "\n") break;
          if (src[i] === "[") inClass = true;
          else if (src[i] === "]") inClass = false;
          else if (src[i] === "/" && !inClass) { push("/"); i++; ok = true; break; }
          push(src[i]);
          i++;
        }
        if (ok) { while (i < n && /[a-z]/.test(src[i])) { push(src[i]); i++; } }
        continue;
      }
      push("/");
      i++;
      continue;
    }
    push(c);
    i++;
  }
  if (lineBuf.length) endLine();
  return out;
}

function stripRust(src) {
  let out = "";
  let lineHasCode = false;
  let lineBuf = "";

  const push = (chunk) => {
    for (const ch of chunk) {
      lineBuf += ch;
      if (!/\s/.test(ch)) lineHasCode = true;
    }
  };
  const endLine = () => {
    if (lineHasCode || lineBuf.trim().length > 0) out += lineBuf.replace(/[ \t]+$/, "") + "\n";
    lineBuf = ""; lineHasCode = false;
  };

  let i = 0;
  const n = src.length;
  while (i < n) {
    const c = src[i];
    const c2 = src[i + 1];

    if (c === "\n") { endLine(); i++; continue; }
    if (c === "/" && c2 === "/") { while (i < n && src[i] !== "\n") i++; continue; }
    if (c === "/" && c2 === "*") {
      let j = i + 2, depth = 1;
      while (j < n && depth > 0) {
        if (src[j] === "/" && src[j + 1] === "*") { depth++; j += 2; continue; }
        if (src[j] === "*" && src[j + 1] === "/") { depth--; j += 2; continue; }
        j++;
      }
      i = j;
      continue;
    }
    if (c === '"') {
      push(c); i++;
      while (i < n) {
        if (src[i] === "\\") { push(src[i] + (src[i + 1] ?? "")); i += 2; continue; }
        push(src[i]);
        if (src[i] === '"') { i++; break; }
        i++;
      }
      continue;
    }
    const prevCh = lastSig(lineBuf);
    const wordBoundary = !/[A-Za-z0-9_$"']/.test(prevCh);
    if (wordBoundary && c === "b" && src[i + 1] === '"') {
      push('b"'); i += 2;
      while (i < n) {
        if (src[i] === "\\") { push(src[i] + (src[i + 1] ?? "")); i += 2; continue; }
        push(src[i]);
        if (src[i] === '"') { i++; break; }
        i++;
      }
      continue;
    }
    if (wordBoundary && c === "r" && (src[i + 1] === '"' || src[i + 1] === "#")) {
      let hashes = 0;
      if (src[i + 1] === "#") { while (src[i + 1 + hashes] === "#") hashes++; }
      if (src[i + 1 + hashes] === '"') {
        const opener = "r" + "#".repeat(hashes) + '"';
        const closer = '"' + "#".repeat(hashes);
        push(opener);
        i += opener.length;
        const idx = src.indexOf(closer, i);
        if (idx === -1) { push(src.slice(i)); i = n; }
        else { push(src.slice(i, idx + closer.length)); i = idx + closer.length; }
        continue;
      }
    }
    if (c === "'") {
      const a = src[i + 1];
      const b = src[i + 2];
      if (a === "\\") {
        push(c); push(a); i += 2;
        while (i < n) { push(src[i]); const done = src[i] === "'"; i++; if (done) break; }
        continue;
      }
      if (b === "'" && a !== undefined) { push(c + a + b); i += 3; continue; }
      if (a && /[A-Za-z0-9_]/.test(a)) {
        if (b === "'") { push(c + a + b); i += 3; continue; }
        push(c);
        i++;
        while (i < n && /[A-Za-z0-9_]/.test(src[i])) { push(src[i]); i++; }
        continue;
      }
      push(c); i++; continue;
    }
    push(c);
    i++;
  }
  if (lineBuf.length) endLine();
  return out;
}

function stripCss(src) {
  let out = "";
  let i = 0;
  const n = src.length;
  while (i < n) {
    if (src[i] === "/" && src[i + 1] === "*") {
      let j = i + 2;
      while (j < n && !(src[j] === "*" && src[j + 1] === "/")) j++;
      i = Math.min(j + 2, n);
      continue;
    }
    if (src[i] === '"') {
      let j = i + 1;
      while (j < n && src[j] !== '"') { if (src[j] === "\\") j++; j++; }
      out += src.slice(i, j + 1);
      i = j + 1;
      continue;
    }
    out += src[i];
    i++;
  }
  return out.replace(/\n{3,}/g, "\n\n").replace(/[ \t]+$/gm, "");
}

function stripHtml(src) {
  return src.replace(/[ \t]*<!--[\s\S]*?-->\s*\n?/g, "").replace(/\n{3,}/g, "\n\n");
}

function walk(dir, exts, acc = []) {
  for (const e of readdirSync(dir)) {
    const p = dir + "/" + e;
    const st = statSync(p);
    if (st.isDirectory()) walk(p, exts, acc);
    else if (exts.some((x) => e.endsWith(x))) acc.push(p);
  }
  return acc;
}

const files = [
  ...walk("src", [".ts", ".tsx"]),
  "vite.config.ts",
  ...walk("src-tauri/src", [".rs"]),
  "src/styles.css",
  "index.html",
  "scripts/gen-icon.mjs",
];

for (const f of files) {
  const src = readFileSync(f, "utf8");
  let out;
  if (f.endsWith(".rs")) out = stripRust(src);
  else if (f.endsWith(".css")) out = stripCss(src);
  else if (f.endsWith(".html")) out = stripHtml(src);
  else out = stripTs(src);
  if (out !== src) {
    writeFileSync(f, out);
    console.log("stripped:", f);
  }
}
console.log("done");
