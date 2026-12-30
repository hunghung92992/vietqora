import test from "node:test";
import assert from "node:assert/strict";
import {
  formatMorphologyHint,
  hasQuizQuestions,
  isSafeMediaUrl,
  normalizeVietnamese,
  parseHotspots,
  resolveKnowledgeThumbnailUrl,
  slugifyVietnamese,
} from "../utils.ts";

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

test("resolveKnowledgeThumbnailUrl prefers safe API thumbnail_url over content_json fallback", () => {
  assert.equal(
    resolveKnowledgeThumbnailUrl({
      thumbnail_url: "https://s3.vietqora.io.vn/vietqora-evidence/slide.jpg?X-Amz-Signature=abc",
      content_json: { thumbnail_url: "" },
    }),
    "https://s3.vietqora.io.vn/vietqora-evidence/slide.jpg?X-Amz-Signature=abc",
  );
  assert.equal(
    resolveKnowledgeThumbnailUrl({
      thumbnail_url: null,
      content_json: { thumbnail_url: "https://cdn.example.org/cover.webp" },
    }),
    "https://cdn.example.org/cover.webp",
  );
  assert.equal(
    resolveKnowledgeThumbnailUrl({
      thumbnail_url: "javascript:alert(1)",
      content_json: { cover_url: "data:image/svg+xml,<svg/>" },
    }),
    null,
  );
});

test("formatMorphologyHint formats object or string without [object Object]", () => {
  assert.equal(
    formatMorphologyHint({ nhận_dạng: "", de_nham: "", can_cu: "" }),
    "Quan sát hình thái và đối chiếu chẩn đoán phân biệt.",
  );
  assert.equal(
    formatMorphologyHint({ nhận_dạng: "Nhân chia 2-5 thùy", de_nham: "Bạch cầu đũa", can_cu: "" }),
    "Nhận dạng: Nhân chia 2-5 thùy · Dễ nhầm: Bạch cầu đũa",
  );
  assert.equal(formatMorphologyHint("Nhân múi chia thùy"), "Nhân múi chia thùy");
});
