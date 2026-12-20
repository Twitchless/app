import { deflateSync, inflateSync } from "node:zlib";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
const ROOT = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const SRC = path.join(ROOT, "src", "assets", "logo.png");
const ICONS = path.join(ROOT, "src-tauri", "icons");
const PUBLIC = path.join(ROOT, "public");
mkdirSync(ICONS, { recursive: true });
mkdirSync(PUBLIC, { recursive: true });
const crcTable = (() => {
  const t = new Int32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c;
  }
  return t;
})();
function crc32(buf) {
  let c = 0 ^ -1;
  for (let i = 0; i < buf.length; i++) c = (c >>> 8) ^ crcTable[(c ^ buf[i]) & 0xff];
  return (c ^ -1) >>> 0;
}
function chunk(type, data) {
  const out = Buffer.alloc(8 + data.length + 4);
  out.writeUInt32BE(data.length, 0);
  out.write(type, 4, "ascii");
  data.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
  return out;
}
function encodePng(rgba, w, h) {
  const stride = w * 4;
  const raw = Buffer.alloc((stride + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8; ihdr[9] = 6; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
function decodePng(buf) {
  const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  if (!buf.subarray(0, 8).equals(sig)) throw new Error("not a png");
  let pos = 8, w = 0, h = 0, depth = 0, ct = 0, interlace = 0;
  const idat = [];
  let plte = null, trns = null;
  while (pos < buf.length) {
    const len = buf.readUInt32BE(pos);
    const type = buf.toString("ascii", pos + 4, pos + 8);
    const data = buf.subarray(pos + 8, pos + 8 + len);
    if (type === "IHDR") {
      w = data.readUInt32BE(0);
      h = data.readUInt32BE(4);
      depth = data[8];
      ct = data[9];
      interlace = data[12];
    } else if (type === "IDAT") idat.push(Buffer.from(data));
    else if (type === "PLTE") plte = Buffer.from(data);
    else if (type === "tRNS") trns = Buffer.from(data);
    else if (type === "IEND") break;
    pos += 12 + len;
  }
  if (depth !== 8) throw new Error("unsupported bit depth " + depth);
  if (interlace) throw new Error("interlaced png not supported");
  const ch = ct === 6 ? 4 : ct === 2 ? 3 : ct === 4 ? 2 : ct === 0 ? 1 : ct === 3 ? 1 : 0;
  if (!ch) throw new Error("unsupported color type " + ct);
  if (ct === 3 && !plte) throw new Error("palette png missing plte");
  const raw = inflateSync(Buffer.concat(idat));
  const bpp = ch;
  const stride = w * bpp;
  if (raw.length < h * (stride + 1)) throw new Error("truncated png data");
  const px = Buffer.alloc(w * h * 4);
  let prev = Buffer.alloc(stride);
  let off = 0;
  const paeth = (a, b, c) => {
    const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
    return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
  };
  for (let y = 0; y < h; y++) {
    const f = raw[off++];
    const line = Buffer.from(raw.subarray(off, off + stride));
    off += stride;
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? line[i - bpp] : 0, b = prev[i], c = i >= bpp ? prev[i - bpp] : 0;
      if (f === 1) line[i] = (line[i] + a) & 255;
      else if (f === 2) line[i] = (line[i] + b) & 255;
      else if (f === 3) line[i] = (line[i] + ((a + b) >> 1)) & 255;
      else if (f === 4) line[i] = (line[i] + paeth(a, b, c)) & 255;
    }
    prev = line;
    for (let x = 0; x < w; x++) {
      const si = x * bpp, di = (y * w + x) * 4;
      let r, g, b, a;
      if (ct === 6) { r = line[si]; g = line[si + 1]; b = line[si + 2]; a = line[si + 3]; }
      else if (ct === 2) { r = line[si]; g = line[si + 1]; b = line[si + 2]; a = 255; }
      else if (ct === 4) { r = g = b = line[si]; a = line[si + 1]; }
      else if (ct === 0) { r = g = b = line[si]; a = 255; }
      else {
        const ix = line[si];
        r = plte[ix * 3]; g = plte[ix * 3 + 1]; b = plte[ix * 3 + 2];
        a = trns && ix < trns.length ? trns[ix] : 255;
      }
      px[di] = r; px[di + 1] = g; px[di + 2] = b; px[di + 3] = a;
    }
  }
  return { w, h, px };
}
function resample(src, dw, dh) {
  const { w, h, px } = src;
  const out = Buffer.alloc(dw * dh * 4);
  const sx = w / dw, sy = h / dh;
  for (let dy = 0; dy < dh; dy++) {
    const y0 = dy * sy, y1 = (dy + 1) * sy;
    for (let dx = 0; dx < dw; dx++) {
      const x0 = dx * sx, x1 = (dx + 1) * sx;
      let r = 0, g = 0, b = 0, a = 0;
      const yStart = Math.floor(y0), yEnd = Math.min(h, Math.ceil(y1));
      const xStart = Math.floor(x0), xEnd = Math.min(w, Math.ceil(x1));
      for (let yi = yStart; yi < yEnd; yi++) {
        const wy = Math.min(y1, yi + 1) - Math.max(y0, yi);
        if (wy <= 0) continue;
        for (let xi = xStart; xi < xEnd; xi++) {
          const wx = Math.min(x1, xi + 1) - Math.max(x0, xi);
          if (wx <= 0) continue;
          const wa = wx * wy, si = (yi * w + xi) * 4, al = px[si + 3] / 255;
          r += px[si] * al * wa;
          g += px[si + 1] * al * wa;
          b += px[si + 2] * al * wa;
          a += px[si + 3] * wa;
        }
      }
      const di = (dy * dw + dx) * 4;
      out[di + 3] = Math.min(255, Math.round(a / (sx * sy)));
      const k = a > 0 ? 255 / a : 0;
      out[di] = Math.min(255, Math.round(r * k));
      out[di + 1] = Math.min(255, Math.round(g * k));
      out[di + 2] = Math.min(255, Math.round(b * k));
    }
  }
  return out;
}
const logo = decodePng(readFileSync(SRC));
console.log(`source: ${logo.w}x${logo.h} rgba`);
const pngTargets = [
  [32, "32x32.png"],
  [128, "128x128.png"],
  [256, "128x128@2x.png"],
  [512, "512x512.png"],
];
for (const [s, name] of pngTargets) {
  writeFileSync(path.join(ICONS, name), encodePng(resample(logo, s, s), s, s));
  console.log(`${name}: ${s}x${s}`);
}
writeFileSync(path.join(PUBLIC, "favicon.png"), encodePng(resample(logo, 256, 256), 256, 256));
console.log("public/favicon.png: 256x256");
const icoSizes = [16, 24, 32, 48, 64, 128, 256];
const rendered = icoSizes.map((s) => [s, encodePng(resample(logo, s, s), s, s)]);
const headerSize = 6 + rendered.length * 16;
let offset = headerSize;
const dir = Buffer.alloc(headerSize);
dir.writeUInt16LE(0, 0);
dir.writeUInt16LE(1, 2);
dir.writeUInt16LE(rendered.length, 4);
rendered.forEach(([s], i) => {
  const o = 6 + i * 16;
  dir[o] = s >= 256 ? 0 : s;
  dir[o + 1] = s >= 256 ? 0 : s;
  dir[o + 2] = 0; dir[o + 3] = 0;
  dir.writeUInt16LE(1, o + 4);
  dir.writeUInt32LE(rendered[i][1].length, o + 8);
  dir.writeUInt32LE(offset, o + 12);
  offset += rendered[i][1].length;
});
writeFileSync(path.join(ICONS, "icon.ico"), Buffer.concat([dir, ...rendered.map(([, p]) => p)]));
console.log(`icon.ico: ${rendered.length} sizes (${icoSizes.join(", ")})`);
