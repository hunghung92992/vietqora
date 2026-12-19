import test from "node:test";
import assert from "node:assert/strict";
import { hasQuizQuestions, isSafeMediaUrl, normalizeVietnamese, parseHotspots, slugifyVietnamese } from "../utils.ts";

test("normalizeVietnamese removes Vietnamese marks and handles đ/Đ", () => {
  assert.equal(normalizeVietnamese("Định lượng Đường huyết"), "dinh luong duong huyet");
});

test("slugifyVietnamese creates a safe ASCII slug", () => {
  assert.equal(slugifyVietnamese("Độ chụm & Độ đúng — Xét nghiệm!"), "do-chum-do-dung-xet-nghiem");
  assert.equal(slugifyVietnamese("  A***B  "), "a-b");
});

test("isSafeMediaUrl only allows HTTPS or local HTTP", () => {
  for (const url of ["https://cdn.example.org/model.glb", "http://127.0.0.1:54321/file", "http://localhost:54321/file"]) {
    assert.equal(isSafeMediaUrl(url), true, url);
  }
  for (const url of ["http://example.com/a", "javascript:alert(1)", "data:video/mp4;base64,AA", "blob:https://site/id", "", "https://%"]) {
    assert.equal(isSafeMediaUrl(url), false, url);
  }
});

test("hasQuizQuestions requires a non-empty quiz array", () => {
  assert.equal(hasQuizQuestions({ quiz: [] }), false);
  assert.equal(hasQuizQuestions({}), false);
  assert.equal(hasQuizQuestions({ quiz: [{ question: "?" }] }), true);
});

test("parseHotspots preserves valid points and skips malformed entries", () => {
  const valid = { id: "screen", label: "Màn hình", description: "Hiển thị kết quả", position: [1, 2, 3] };
  assert.deepEqual(parseHotspots([valid, { ...valid, id: "bad", position: [1, 2] }, null, "x"]), [valid]);
  assert.deepEqual(parseHotspots({ bad: true }), []);
  assert.doesNotThrow(() => parseHotspots([undefined, { position: [0, NaN, 1] }]));
});
