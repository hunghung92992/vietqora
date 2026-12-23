import * as React from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ApiError } from "@/lib/api";
import { documentsApi } from "./api";
import type { DocumentCreatePayload, DocumentUpdatePayload, ReindexDocumentResponse } from "./types";

export interface DocumentsNotice {
  kind: "ok" | "err";
  text: string;
}

export function useDocumentsMutations(
  tenantId: string,
  setNotice: (notice: DocumentsNotice | null) => void,
) {
  const qc = useQueryClient();
  const showErr = (e: unknown) =>
    setNotice({
      kind: "err",
      text: e instanceof ApiError ? e.detail : "Thao tác tài liệu không thành công.",
    });
  const invalidate = () => {
    void qc.invalidateQueries({ queryKey: ["documents", tenantId] });
    void qc.invalidateQueries({ queryKey: ["iso2429", tenantId] });
  };

  const createMut = useMutation({
    mutationFn: (body: DocumentCreatePayload) => documentsApi.create(body),
    onSuccess: (doc) => {
      setNotice({ kind: "ok", text: `Đã tạo tài liệu nháp ${doc.doc_code} (v${doc.version}).` });
      invalidate();
    },
    onError: showErr,
  });

  const updateMut = useMutation({
    mutationFn: ({ id, body }: { id: string; body: DocumentUpdatePayload }) =>
      documentsApi.update(id, body),
    onSuccess: (doc) => {
      setNotice({ kind: "ok", text: `Đã cập nhật tài liệu ${doc.doc_code} (v${doc.version}).` });
      invalidate();
    },
    onError: showErr,
  });

  const submitMut = useMutation({
    mutationFn: (id: string) => documentsApi.submit(id),
    onSuccess: (doc) => {
      setNotice({ kind: "ok", text: `Đã gửi duyệt tài liệu ${doc.doc_code} (v${doc.version}).` });
      invalidate();
    },
    onError: showErr,
  });

  const publishMut = useMutation({
    mutationFn: (id: string) => documentsApi.publish(id),
    onSuccess: (doc) => {
      setNotice({
        kind: "ok",
        text: `Đã ban hành ${doc.doc_code} (v${doc.version}) — tự động đồng bộ sang Tủ 2429-BYT.`,
      });
      invalidate();
    },
    onError: showErr,
  });

  const obsoleteMut = useMutation({
    mutationFn: (id: string) => documentsApi.obsolete(id),
    onSuccess: (doc) => {
      setNotice({ kind: "ok", text: `Đã thu hồi (Obsolete) ${doc.doc_code} (v${doc.version}).` });
      invalidate();
    },
    onError: showErr,
  });

  const [lastIndexedByDoc, setLastIndexedByDoc] = React.useState<
    Record<string, ReindexDocumentResponse>
  >({});

  const ackMut = useMutation({
    mutationFn: (id: string) => documentsApi.ack(id),
    onSuccess: () => {
      setNotice({ kind: "ok", text: "Đã ghi nhận xác nhận đã đọc tài liệu." });
      invalidate();
    },
    onError: showErr,
  });

  const reindexMut = useMutation({
    mutationFn: (id: string) => documentsApi.reindex(id),
    onSuccess: (res) => {
      setLastIndexedByDoc((prev) => ({ ...prev, [res.document_id]: res }));
      const modeLabel = res.fallback_metadata
        ? "từ siêu dữ liệu SOP"
        : "từ nội dung tệp gốc đã xác minh SHA-256";
      setNotice({
        kind: "ok",
        text: `Đã lập chỉ mục AI thành công (${res.indexed_chunks} đoạn trích dẫn ${modeLabel}). Trợ lý AI có thể tra cứu tài liệu này ngay.`,
      });
    },
    onError: showErr,
  });

  const anyBusy =
    createMut.isPending ||
    updateMut.isPending ||
    submitMut.isPending ||
    publishMut.isPending ||
    obsoleteMut.isPending ||
    ackMut.isPending ||
    reindexMut.isPending;

  return {
    createMut,
    updateMut,
    submitMut,
    publishMut,
    obsoleteMut,
    ackMut,
    reindexMut,
    lastIndexedByDoc,
    anyBusy,
  };
}
