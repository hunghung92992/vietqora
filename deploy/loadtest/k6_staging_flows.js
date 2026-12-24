import http from "k6/http";
import { check, group, sleep } from "k6";

// VIETQORA multi-step k6 load test — LOCAL / STAGING WITH FAKE SEED DATA ONLY.
const BASE_URL = __ENV.BASE_URL || "http://127.0.0.1:3000";
const SEED_USER = __ENV.LOADTEST_USER || "LABA-ADM";
const SEED_PASS = __ENV.LOADTEST_PASSWORD || "VietqoraDemo#2026";
const ALLOW_STAGING = __ENV.ALLOW_STAGING_LOADTEST === "1";

export const options = {
  scenarios: {
    staging_clinical_reads: {
      executor: "ramping-vus",
      startVUs: 1,
      stages: [
        { duration: "5s", target: 4 },
        { duration: "10s", target: 6 },
        { duration: "5s", target: 0 },
      ],
      gracefulRampDown: "3s",
    },
  },
  thresholds: {
    http_req_failed: ["rate<0.01"],
    http_req_duration: ["p(95)<300"],
  },
};

function assertSafeLocalOrStagingTarget(url) {
  const isLocal = /^http:\/\/(127\.0\.0\.1|localhost)(:\d+)?(\/|$)/.test(url);
  if (!isLocal && !ALLOW_STAGING) {
    throw new Error(
      `BLOCKED: Refusing to run k6 against non-local target (${url}). Only localhost or approved staging (ALLOW_STAGING_LOADTEST=1) with fake data is allowed.`
    );
  }
}

export function setup() {
  assertSafeLocalOrStagingTarget(BASE_URL);
  const res = http.post(
    `${BASE_URL}/api/v1/auth/login`,
    JSON.stringify({ identifier: SEED_USER, password: SEED_PASS }),
    { headers: { "Content-Type": "application/json" } }
  );
  const ok = check(res, {
    "setup login 200": (r) => r.status === 200,
    "setup returns access_token": (r) => Boolean(r.json("data.access_token")),
  });
  if (!ok) {
    throw new Error(`Setup login failed: status=${res.status} body=${res.body}`);
  }
  return { token: res.json("data.access_token") };
}

export default function (data) {
  const params = {
    headers: {
      Authorization: `Bearer ${data.token}`,
      Accept: "application/json",
    },
  };

  group("health_and_dashboard", () => {
    const h = http.get(`${BASE_URL}/health`);
    check(h, { "health 200": (r) => r.status === 200 });

    const dash = http.get(`${BASE_URL}/api/v1/dashboard/summary`, params);
    check(dash, {
      "dashboard 200": (r) => r.status === 200,
      "dashboard fast (<300ms)": (r) => r.timings.duration < 300,
    });
  });

  group("clinical_dossiers_and_ai", () => {
    const eqa = http.get(`${BASE_URL}/api/v1/eqa/programs`, params);
    check(eqa, { "eqa programs 200": (r) => r.status === 200 });

    const iso = http.get(`${BASE_URL}/api/v1/iso2429/cabinets/2026`, params);
    check(iso, { "iso2429 200": (r) => r.status === 200 });

    const hiv = http.get(`${BASE_URL}/api/v1/hiv-dossier/cabinets/2026`, params);
    check(hiv, { "hiv dossier 200": (r) => r.status === 200 });

    const ai = http.get(`${BASE_URL}/api/v1/assistant/status`, params);
    check(ai, { "assistant status 200": (r) => r.status === 200 });
  });

  sleep(0.3);
}
