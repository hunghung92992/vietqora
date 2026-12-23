import assert from "node:assert/strict";
import test from "node:test";
import { getSuggestedPrompts, sanitizeRouteForApi } from "../prompts.ts";

test("Assistant suggests role-aware SOP RAG prompts on /documents and /iso-2429", () => {
  const docAdmin = getSuggestedPrompts("/documents", "LAB_ADMIN");
  const docStaff = getSuggestedPrompts("/documents", "LAB_STAFF");
  const docViewer = getSuggestedPrompts("/documents", "VIEWER");
  assert.equal(docAdmin.length, 3);
  assert.equal(docStaff.length, 3);
  assert.equal(docViewer.length, 3);
  assert.ok(docAdmin.some((p) => p.label.includes("chỉ mục AI")));
  assert.ok(docViewer.every((p) => !p.prompt.includes("ban hành") && !p.prompt.includes("chỉ mục AI")));

  const isoViewer = getSuggestedPrompts("/iso-2429", "VIEWER");
  assert.equal(isoViewer.length, 3);
  assert.ok(isoViewer.some((p) => p.label.includes("SOP")));
  assert.equal(sanitizeRouteForApi("/documents"), "/documents");
  assert.equal(sanitizeRouteForApi("/iso-2429"), "/iso-2429");
});
