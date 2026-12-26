#!/usr/bin/env node
// Sinh trọn bộ khóa bí mật & khóa bất đối xứng ES256 (EC P-256 JWK) cho GoTrue tự host trên OCI Always Free.
// Không phụ thuộc gói npm ngoài (chỉ dùng node:crypto có sẵn trên Node 20+/22+).
// Cách chạy:
//   node deploy/scripts/gen_gotrue_es256.mjs

import crypto from "node:crypto";

const kid = "vietqora-es256-1";
const { privateKey, publicKey } = crypto.generateKeyPairSync("ec", {
  namedCurve: "prime256v1",
});

const privJwk = privateKey.export({ format: "jwk" });
const fullJwk = {
  ...privJwk,
  alg: "ES256",
  use: "sig",
  kid,
  key_ops: ["sign", "verify"],
};

function b64url(input) {
  return Buffer.from(input)
    .toString("base64")
    .replace(/=/g, "")
    .replace(/\+/g, "-")
    .replace(/\//g, "_");
}

function signEs256Jwt(payload) {
  const header = b64url(JSON.stringify({ alg: "ES256", typ: "JWT", kid }));
  const body = b64url(JSON.stringify(payload));
  const signingInput = `${header}.${body}`;
  const sig = crypto.sign("sha256", Buffer.from(signingInput), {
    key: privateKey,
    dsaEncoding: "ieee-p1363",
  });
  return `${signingInput}.${b64url(sig)}`;
}

const now = Math.floor(Date.now() / 1000);
const tenYears = now + 10 * 365 * 24 * 3600;
const issuer = "http://nginx:54321/auth/v1";

const anonJwt = signEs256Jwt({ role: "anon", iss: issuer, iat: now, exp: tenYears });
const serviceJwt = signEs256Jwt({ role: "service_role", iss: issuer, iat: now, exp: tenYears });

// Tự kiểm chứng chữ ký trước khi xuất
const [h, p, s] = serviceJwt.split(".");
const ok = crypto.verify(
  "sha256",
  Buffer.from(`${h}.${p}`),
  { key: publicKey, dsaEncoding: "ieee-p1363" },
  Buffer.from(s.replace(/-/g, "+").replace(/_/g, "/"), "base64"),
);
if (!ok) {
  console.error("ERROR: ES256 self-verification failed");
  process.exit(1);
}

const randHex = (bytes) => crypto.randomBytes(bytes).toString("hex");

console.log("# Dán các dòng dưới đây vào deploy/.env.prod (chmod 600, KHÔNG commit):");
console.log(`POSTGRES_PASSWORD=${randHex(24)}`);
console.log(`TOTP_ENC_KEY=${randHex(32)}`);
console.log(`BACKUP_ENC_KEY=${randHex(32)}`);
console.log(`GOTRUE_JWT_SECRET=${randHex(32)}`);
console.log(`GOTRUE_JWT_KEYS='${JSON.stringify([fullJwk])}'`);
console.log(`SUPABASE_PUBLISHABLE_KEY=${anonJwt}`);
console.log(`SUPABASE_SECRET_KEY=${serviceJwt}`);
