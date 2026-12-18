import type { KnowledgeModuleConfig, ModuleCode } from "./types";

export const MODULES: Record<ModuleCode, KnowledgeModuleConfig> = {
  "MOD-005": {
    code: "MOD-005",
    path: "/slides",
    title: "Atlas Tiêu bản Kính hiển vi",
    shortTitle: "Tiêu bản",
    icon: "Microscope",
    filters: ["Huyết học", "Vi khuẩn", "Cặn nước tiểu", "Ký sinh trùng"],
    contentTemplate: {
      specialty: "HEMATOLOGY",
      specimen_type: "Máu ngoại vi",
      morphology: { nhận_dạng: "", de_nham: "", can_cu: "" },
      quiz: [],
    },
  },
  "MOD-006": {
    code: "MOD-006",
    path: "/test-library",
    title: "Thư viện Xét nghiệm",
    shortTitle: "Xét nghiệm",
    icon: "BookOpen",
    filters: ["Hóa sinh", "Huyết học", "Miễn dịch", "Vi sinh", "Sinh học phân tử", "Giải phẫu bệnh"],
    contentTemplate: {
      specialty: "Hóa sinh",
      specimen_type: "",
      reference_range: "",
      clinical_meaning: { tăng: "", giảm: "" },
      interference: [],
      disclaimer: "Chỉ mang tính tham khảo — xác nhận lại theo CLSI EP28 trước khi áp dụng",
    },
  },
  "MOD-007": {
    code: "MOD-007",
    path: "/3d-simulation",
    title: "Mô phỏng 3D & Video",
    shortTitle: "Mô phỏng",
    icon: "Box",
    filters: ["Thiết bị", "Quy trình", "Video", "Mô hình 3D"],
    contentTemplate: { media_url: "", media_type: "", hotspots: [] },
  },
  "MOD-008": {
    code: "MOD-008",
    path: "/regulations",
    title: "Văn bản Pháp luật",
    shortTitle: "Pháp luật",
    icon: "Scale",
    filters: ["Quyết định", "Luật", "Thông tư", "Tiêu chuẩn"],
    contentTemplate: { document_number: "", issued_at: "", effective_at: "", attachment_url: "" },
  },
  "MOD-009": {
    code: "MOD-009",
    path: "/news",
    title: "Tin tức chuyên ngành",
    shortTitle: "Tin tức",
    icon: "Newspaper",
    filters: ["Chất lượng xét nghiệm", "Vi sinh", "Huyết học", "Thông báo nội bộ"],
    contentTemplate: { category: "", summary: "", body: "" },
  },
  "MOD-010": {
    code: "MOD-010",
    path: "/articles",
    title: "Bài viết chuyên môn",
    shortTitle: "Bài viết",
    icon: "FileText",
    filters: ["Đào tạo CME", "Hướng dẫn", "Nghiên cứu"],
    contentTemplate: { category: "", summary: "", body: "", references: [] },
  },
};

export const MODULE_CODES = Object.keys(MODULES) as ModuleCode[];
