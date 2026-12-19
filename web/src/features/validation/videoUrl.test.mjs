import test from "node:test";
import assert from "node:assert/strict";
import { isAllowedVideoPlaybackUrl, resolveVideoUrl } from "./videoUrl.ts";

test("allows secure video playback URLs and local HTTP development servers only", () => {
  for (const url of [
    "https://media.example.org/training.mp4?token=abc",
    "https://localhost/training.mp4",
    "http://localhost:54321/training.mp4",
    "http://127.0.0.1:54321/training.mp4",
  ]) {
    assert.equal(isAllowedVideoPlaybackUrl(url), true, url);
  }
  for (const url of [
    "http://media.example.org/training.mp4",
    "http://127.0.0.2/training.mp4",
    "http://localhost.example.org/training.mp4",
    "javascript:alert(1)",
    "https://user:password@media.example.org/training.mp4",
  ]) {
    assert.equal(isAllowedVideoPlaybackUrl(url), false, url);
  }
});

test("resolves supported YouTube URLs to privacy-enhanced embeds", () => {
  for (const href of [
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
    "https://youtu.be/dQw4w9WgXcQ?t=4",
    "https://youtube.com/embed/dQw4w9WgXcQ",
  ]) {
    assert.deepEqual(resolveVideoUrl(href), {
      kind: "iframe",
      embedUrl: "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
    });
  }
});

test("resolves Vimeo and Google Drive preview URLs", () => {
  assert.deepEqual(resolveVideoUrl("https://vimeo.com/123456789"), {
    kind: "iframe",
    embedUrl: "https://player.vimeo.com/video/123456789",
  });
  assert.deepEqual(
    resolveVideoUrl("https://drive.google.com/file/d/abc_DEF-123/view?usp=sharing"),
    { kind: "iframe", embedUrl: "https://drive.google.com/file/d/abc_DEF-123/preview" },
  );
});

test("keeps direct HTTPS video and external links in separate render modes", () => {
  assert.deepEqual(resolveVideoUrl("https://media.example.org/training.mp4?token=abc"), {
    kind: "video",
    src: "https://media.example.org/training.mp4?token=abc",
  });
  assert.deepEqual(resolveVideoUrl("https://media.example.org/training.webm"), {
    kind: "video",
    src: "https://media.example.org/training.webm",
  });
  assert.deepEqual(resolveVideoUrl("https://example.org/guide"), {
    kind: "external",
    href: "https://example.org/guide",
  });
});

test("rejects insecure schemes, credentials, local hosts and private IP addresses", () => {
  const invalid = [
    "http://example.org/video.mp4",
    "javascript:alert(1)",
    "data:text/html,hello",
    "https://u:p@example.org/video.mp4",
    "https://localhost/video.mp4",
    "https://printer.local/video.mp4",
    "https://127.0.0.1/video.mp4",
    "https://10.1.2.3/video.mp4",
    "https://172.16.0.1/video.mp4",
    "https://172.31.255.254/video.mp4",
    "https://192.168.1.2/video.mp4",
    "https://169.254.10.20/video.mp4",
    "https://[::1]/video.mp4",
  ];
  for (const href of invalid) {
    assert.deepEqual(resolveVideoUrl(href), { kind: "invalid" }, href);
  }
});
