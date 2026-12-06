import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Pencil, Plus, Search } from "lucide-react";

import {
  DEPARTMENT_LABELS,
  DEPARTMENT_OPTIONS,
  TEA_SOURCE_LABELS,
  TEA_SOURCE_OPTIONS,
  TEST_DATA_TYPE_META,
  formatNum,
} from "@/components/mod003_cat/constants";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { ApiError, apiClient } from "@/lib/api";
import type {
  CreateTestCatalogRequest,
  TeaSource,
  TestCatalogDto,
  TestDataType,
  UpdateTestCatalogRequest,
} from "@/lib/types";

const EMPTY_TESTS: TestCatalogDto[] = [];

interface TestsCatalogTabProps {
  canManageCatalogs: boolean;
}

export function TestsCatalogTab({ canManageCatalogs }: TestsCatalogTabProps) {
  const [search, setSearch] = React.useState("");
  const [department, setDepartment] = React.useState<string>("");
  const [dataType, setDataType] = React.useState<string>("");
  const [activeFilter, setActiveFilter] = React.useState<"ALL" | "ACTIVE" | "INACTIVE">("ACTIVE");

  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [editingTest, setEditingTest] = React.useState<TestCatalogDto | null>(null);

  const testsQuery = useQuery({
    queryKey: ["mod003-cat", "tests", { search, department, dataType, activeFilter }],
    queryFn: () =>
      apiClient.listTestCatalogs({
        q: search.trim() || undefined,
        department: department || undefined,
        data_type: dataType || undefined,
        is_active:
          activeFilter === "ACTIVE"
            ? true
            : activeFilter === "INACTIVE"
              ? false
              : undefined,
      }),
  });

  const items = testsQuery.data ?? EMPTY_TESTS;
  const columnCount = canManageCatalogs ? 10 : 7;

  function handleOpenCreate() {
    setEditingTest(null);
    setDrawerOpen(true);
  }

  function handleOpenEdit(item: TestCatalogDto) {
    setEditingTest(item);
    setDrawerOpen(true);
  }

  return (
    <div className="space-y-3">
      {/* Thanh bộ lọc gọn */}
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border bg-card p-3">
        <div className="flex min-w-0 flex-[1_1_28rem] flex-wrap items-center gap-2">
          <div className="relative w-full sm:w-auto sm:min-w-[200px] sm:flex-1">
            <Search
              className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground"
              aria-hidden="true"
            />
            <Input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Tìm mã hoặc tên xét nghiệm…"
              className="h-8 pl-8 text-xs"
              aria-label="Tìm xét nghiệm"
            />
          </div>

          <select
            value={department}
            onChange={(e) => setDepartment(e.target.value)}
            aria-label="Lọc theo khoa bộ phận"
            className="h-8 rounded-md border border-input bg-card px-2.5 text-xs text-foreground"
          >
            <option value="">Tất cả Khoa/Bộ phận</option>
            {DEPARTMENT_OPTIONS.map((d) => (
              <option key={d.value} value={d.value}>
                {d.label}
              </option>
            ))}
          </select>

          <select
            value={dataType}
            onChange={(e) => setDataType(e.target.value)}
            aria-label="Lọc theo kiểu kết quả"
            className="h-8 rounded-md border border-input bg-card px-2.5 text-xs text-foreground"
          >
            <option value="">Tất cả kiểu kết quả</option>
            <option value="QUANT">Định lượng</option>
            <option value="SEMI_QUANT">Bán định lượng</option>
            <option value="QUAL">Định tính</option>
          </select>

          <select
            value={activeFilter}
            onChange={(e) =>
              setActiveFilter(e.target.value as "ALL" | "ACTIVE" | "INACTIVE")
            }
            aria-label="Lọc theo trạng thái hoạt động"
            className="h-8 rounded-md border border-input bg-card px-2.5 text-xs text-foreground"
          >
            <option value="ACTIVE">Đang hoạt động</option>
            <option value="ALL">Tất cả trạng thái</option>
            <option value="INACTIVE">Ngừng sử dụng</option>
          </select>
        </div>

        {canManageCatalogs && (
          <Button size="sm" className="h-8 gap-1.5 text-xs" onClick={handleOpenCreate}>
            <Plus className="size-3.5" aria-hidden="true" />
            Thêm Xét nghiệm
          </Button>
        )}
      </div>

      {/* Bảng danh mục xét nghiệm chuẩn Clinical Compact (36–40px + tabular-nums) */}
      <div className="overflow-hidden rounded-lg border border-border bg-card">
        <div className="overflow-x-auto">
          <table className="w-full border-collapse text-left text-xs">
            <thead>
              <tr className="h-9 border-b border-border bg-muted/40 text-[11px] font-semibold text-muted-foreground">
                <th scope="col" className="px-3">
                  Mã XN
                </th>
                <th scope="col" className="px-3">
                  Tên Xét nghiệm
                </th>
                <th scope="col" className="px-3">
                  Khoa / Bộ phận
                </th>
                <th scope="col" className="px-3">
                  Kiểu kết quả
                </th>
                <th scope="col" className="px-3">
                  Đơn vị
                </th>
                <th scope="col" className="px-3 text-right">
                  TEa (%)
                </th>
                {canManageCatalogs && (
                  <>
                    <th scope="col" className="px-3">Nguồn TEa</th>
                    <th scope="col" className="px-3 text-right">Thập phân</th>
                  </>
                )}
                <th scope="col" className="px-3">
                  Trạng thái
                </th>
                {canManageCatalogs && (
                  <th scope="col" className="px-3 text-right">
                    Thao tác
                  </th>
                )}
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {testsQuery.isLoading ? (
                <tr>
                  <td
                    colSpan={columnCount}
                    className="px-3 py-8 text-center text-muted-foreground"
                  >
                    Đang tải danh mục xét nghiệm…
                  </td>
                </tr>
              ) : testsQuery.isError ? (
                <tr>
                  <td
                    colSpan={columnCount}
                    className="px-3 py-8 text-center text-destructive"
                  >
                    {(testsQuery.error as Error)?.message || "Không tải được danh mục xét nghiệm."}
                  </td>
                </tr>
              ) : items.length === 0 ? (
                <tr>
                  <td
                    colSpan={columnCount}
                    className="px-3 py-8 text-center text-muted-foreground"
                  >
                    Chưa có xét nghiệm nào phù hợp bộ lọc.
                  </td>
                </tr>
              ) : (
                items.map((item) => {
                  const typeMeta = TEST_DATA_TYPE_META[item.data_type];
                  return (
                    <tr
                      key={item.id}
                      className="h-10 transition-colors hover:bg-muted/30"
                    >
                      <td className="px-3 font-mono font-semibold text-foreground whitespace-nowrap">
                        {item.code}
                      </td>
                      <td className="px-3 font-medium text-foreground">
                        <div className="max-w-[260px] truncate" title={item.name}>
                          {item.name}
                        </div>
                        {item.data_type === "SEMI_QUANT" &&
                          item.semi_quant_scale_json?.levels?.length ? (
                          <div className="text-[10px] text-muted-foreground">
                            Thang: {item.semi_quant_scale_json.levels.join(" · ")}
                          </div>
                        ) : null}
                      </td>
                      <td className="px-3 text-muted-foreground whitespace-nowrap">
                        {DEPARTMENT_LABELS[item.department] ?? item.department}
                      </td>
                      <td className="px-3 whitespace-nowrap">
                        <Badge variant={typeMeta.variant}>{typeMeta.shortLabel}</Badge>
                      </td>
                      <td className="px-3 text-muted-foreground whitespace-nowrap">
                        {item.unit || "—"}
                      </td>
                      <td className="px-3 text-right font-medium tabular-nums whitespace-nowrap">
                        {item.tea_percent !== null ? `${formatNum(item.tea_percent, 1)}%` : "—"}
                      </td>
                      {canManageCatalogs && (
                        <>
                          <td className="px-3 text-muted-foreground whitespace-nowrap">
                            {item.tea_source ? TEA_SOURCE_LABELS[item.tea_source] ?? item.tea_source : "—"}
                          </td>
                          <td className="px-3 text-right tabular-nums whitespace-nowrap">
                            {item.data_type === "QUANT" ? item.decimal_places : "—"}
                          </td>
                        </>
                      )}
                      <td className="px-3 whitespace-nowrap">
                        <Badge variant={item.is_active ? "success" : "secondary"}>
                          {item.is_active ? "Hoạt động" : "Ngừng dùng"}
                        </Badge>
                      </td>
                      {canManageCatalogs && (
                        <td className="px-3 text-right whitespace-nowrap">
                          <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            className="h-7 gap-1 px-2 text-xs"
                            onClick={() => handleOpenEdit(item)}
                            aria-label={`Sửa xét nghiệm ${item.code}`}
                          >
                            <Pencil className="size-3" aria-hidden="true" />
                            Sửa
                          </Button>
                        </td>
                      )}
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>

      {canManageCatalogs && (
        <TestCatalogFormDrawer
          open={drawerOpen}
          onClose={() => setDrawerOpen(false)}
          editingTest={editingTest}
        />
      )}
    </div>
  );
}

interface TestCatalogFormDrawerProps {
  open: boolean;
  onClose: () => void;
  editingTest: TestCatalogDto | null;
}

function TestCatalogFormDrawer({
  open,
  onClose,
  editingTest,
}: TestCatalogFormDrawerProps) {
  const queryClient = useQueryClient();
  const isEdit = Boolean(editingTest);

  const [code, setCode] = React.useState("");
  const [name, setName] = React.useState("");
  const [department, setDepartment] = React.useState("BIOCHEMISTRY");
  const [dataType, setDataType] = React.useState<TestDataType>("QUANT");
  const [unit, setUnit] = React.useState("");
  const [teaPercent, setTeaPercent] = React.useState("");
  const [teaSource, setTeaSource] = React.useState<string>("");
  const [decimalPlaces, setDecimalPlaces] = React.useState("2");
  const [scaleLevelsText, setScaleLevelsText] = React.useState("NEG, TRACE, 1+, 2+, 3+");
  const [toleranceSteps, setToleranceSteps] = React.useState("1");
  const [isActive, setIsActive] = React.useState(true);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  const prevOpenRef = React.useRef(false);
  const lastEditIdRef = React.useRef<string | null>(null);

  React.useEffect(() => {
    const justOpened = open && !prevOpenRef.current;
    const targetChanged = open && (editingTest?.id ?? null) !== lastEditIdRef.current;
    prevOpenRef.current = open;
    if (!justOpened && !targetChanged) return;
    lastEditIdRef.current = editingTest?.id ?? null;

    setErrorMsg(null);
    if (editingTest) {
      setCode(editingTest.code);
      setName(editingTest.name);
      setDepartment(editingTest.department);
      setDataType(editingTest.data_type);
      setUnit(editingTest.unit ?? "");
      setTeaPercent(editingTest.tea_percent !== null ? String(editingTest.tea_percent) : "");
      setTeaSource(editingTest.tea_source ?? "");
      setDecimalPlaces(String(editingTest.decimal_places ?? 2));
      setScaleLevelsText(
        editingTest.semi_quant_scale_json?.levels?.join(", ") ??
          "NEG, TRACE, 1+, 2+, 3+",
      );
      setToleranceSteps(
        String(editingTest.semi_quant_scale_json?.tolerance_steps ?? 1),
      );
      setIsActive(editingTest.is_active);
    } else {
      setCode("");
      setName("");
      setDepartment("BIOCHEMISTRY");
      setDataType("QUANT");
      setUnit("");
      setTeaPercent("");
      setTeaSource("CLIA");
      setDecimalPlaces("2");
      setScaleLevelsText("NEG, TRACE, 1+, 2+, 3+");
      setToleranceSteps("1");
      setIsActive(true);
    }
  }, [open, editingTest]);

  const saveMutation = useMutation({
    mutationFn: async () => {
      const trimmedName = name.trim();
      if (!trimmedName) throw new Error("Vui lòng nhập tên xét nghiệm.");

      let parsedTea: number | null = null;
      if (teaPercent.trim() !== "") {
        parsedTea = Number(teaPercent.replace(",", "."));
        if (!Number.isFinite(parsedTea) || parsedTea <= 0 || parsedTea > 1000) {
          throw new Error("TEa (%) phải nằm trong khoảng (0, 1000].");
        }
      }

      const parsedDecimals = Math.min(6, Math.max(0, Number.parseInt(decimalPlaces, 10) || 0));

      let semiScale = null;
      if (dataType === "SEMI_QUANT") {
        const levels = scaleLevelsText
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean);
        if (levels.length < 2) {
          throw new Error("Xét nghiệm bán định lượng cần tối thiểu 2 bậc (ngăn cách dấu phẩy).");
        }
        semiScale = {
          levels,
          tolerance_steps: Math.max(0, Number.parseInt(toleranceSteps, 10) || 0),
        };
      }

      if (editingTest) {
        const payload: UpdateTestCatalogRequest = {
          name: trimmedName,
          department,
          data_type: dataType,
          unit: dataType === "QUAL" ? null : unit.trim() || null,
          tea_percent: dataType === "QUANT" ? parsedTea : null,
          tea_source:
            dataType === "QUANT" && teaSource ? (teaSource as TeaSource) : null,
          decimal_places: dataType === "QUANT" ? parsedDecimals : 0,
          semi_quant_scale_json: semiScale,
          is_active: isActive,
        };
        return apiClient.updateTestCatalog(editingTest.id, payload);
      }

      const trimmedCode = code.trim().toUpperCase();
      if (!trimmedCode) throw new Error("Vui lòng nhập mã xét nghiệm.");

      const payload: CreateTestCatalogRequest = {
        code: trimmedCode,
        name: trimmedName,
        department,
        data_type: dataType,
        unit: dataType === "QUAL" ? null : unit.trim() || null,
        tea_percent: dataType === "QUANT" ? parsedTea : null,
        tea_source:
          dataType === "QUANT" && teaSource ? (teaSource as TeaSource) : null,
        decimal_places: dataType === "QUANT" ? parsedDecimals : 0,
        semi_quant_scale_json: semiScale,
        is_active: isActive,
      };
      return apiClient.createTestCatalog(payload);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "tests"] });
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "chains"] });
      onClose();
    },
    onError: (err) => {
      if (err instanceof ApiError) setErrorMsg(err.detail);
      else if (err instanceof Error) setErrorMsg(err.message);
      else setErrorMsg("Không thể lưu xét nghiệm.");
    },
  });

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size={dataType === "SEMI_QUANT" ? "lg" : "sm"}
      title={isEdit ? `Cập nhật Xét nghiệm · ${editingTest?.code}` : "Thêm Xét nghiệm mới"}
      description="Hỗ trợ Định lượng (TEa%), Bán định lượng (Thang bậc) và Định tính."
      footer={
        <div className="flex items-center justify-end gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            Hủy
          </Button>
          <Button
            type="submit"
            form="test-catalog-form"
            size="sm"
            disabled={saveMutation.isPending}
          >
            {saveMutation.isPending ? "Đang lưu…" : isEdit ? "Lưu thay đổi" : "Tạo Xét nghiệm"}
          </Button>
        </div>
      }
    >
      <form
        id="test-catalog-form"
        className="space-y-4"
        onSubmit={(e) => {
          e.preventDefault();
          setErrorMsg(null);
          saveMutation.mutate();
        }}
      >
        {errorMsg && (
          <div
            role="alert"
            className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive"
          >
            {errorMsg}
          </div>
        )}

        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label htmlFor="test-code">Mã Xét nghiệm *</Label>
            <Input
              id="test-code"
              value={code}
              onChange={(e) => setCode(e.target.value)}
              disabled={isEdit}
              placeholder="VD: GLU, AST, HBSAG"
              required
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="test-dept">Khoa / Bộ phận *</Label>
            <select
              id="test-dept"
              value={department}
              onChange={(e) => setDepartment(e.target.value)}
              className="h-9 w-full rounded-md border border-input bg-card px-2.5 text-sm"
            >
              {DEPARTMENT_OPTIONS.map((d) => (
                <option key={d.value} value={d.value}>
                  {d.label}
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="test-name">Tên Xét nghiệm *</Label>
          <Input
            id="test-name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="VD: Glucose huyết tương, HBsAg test nhanh…"
            required
          />
        </div>

        <div className="space-y-1.5">
          <Label>Kiểu dữ liệu kết quả *</Label>
          <div className="grid grid-cols-3 gap-2" role="group" aria-label="Kiểu dữ liệu kết quả">
            {(["QUANT", "SEMI_QUANT", "QUAL"] as TestDataType[]).map((dt) => (
              <button
                key={dt}
                type="button"
                aria-pressed={dataType === dt}
                onClick={() => setDataType(dt)}
                className={`rounded-md border px-2.5 py-2 text-xs font-medium transition-colors ${
                  dataType === dt
                    ? "border-primary bg-primary/10 text-primary"
                    : "border-border bg-card text-muted-foreground hover:bg-muted"
                }`}
              >
                {TEST_DATA_TYPE_META[dt].label}
              </button>
            ))}
          </div>
        </div>

        {dataType === "QUANT" && (
          <div className="grid gap-3 rounded-md border border-border bg-muted/20 p-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="test-unit">Đơn vị đo</Label>
              <Input
                id="test-unit"
                value={unit}
                onChange={(e) => setUnit(e.target.value)}
                placeholder="VD: mmol/L, U/L, g/L"
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="test-decimals">Số chữ số thập phân</Label>
              <Input
                id="test-decimals"
                type="number"
                min={0}
                max={6}
                value={decimalPlaces}
                onChange={(e) => setDecimalPlaces(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="test-tea">Giới hạn sai số TEa (%)</Label>
              <Input
                id="test-tea"
                type="number"
                step="0.1"
                min={0.1}
                max={1000}
                value={teaPercent}
                onChange={(e) => setTeaPercent(e.target.value)}
                placeholder="VD: 10.0"
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="test-tea-source">Nguồn chuẩn TEa</Label>
              <select
                id="test-tea-source"
                value={teaSource}
                onChange={(e) => setTeaSource(e.target.value)}
                className="h-9 w-full rounded-md border border-input bg-card px-2.5 text-sm"
              >
                <option value="">— Chọn nguồn —</option>
                {TEA_SOURCE_OPTIONS.map((t) => (
                  <option key={t.value} value={t.value}>
                    {t.label}
                  </option>
                ))}
              </select>
            </div>
          </div>
        )}

        {dataType === "SEMI_QUANT" && (
          <div className="space-y-3 rounded-md border border-border bg-muted/20 p-3">
            <div className="space-y-1.5">
              <Label htmlFor="semi-levels">
                Thang bậc kết quả (ngăn cách dấu phẩy) *
              </Label>
              <Input
                id="semi-levels"
                value={scaleLevelsText}
                onChange={(e) => setScaleLevelsText(e.target.value)}
                placeholder="NEG, TRACE, 1+, 2+, 3+, 4+"
              />
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="semi-unit">Đơn vị hiển thị (tùy chọn)</Label>
                <Input
                  id="semi-unit"
                  value={unit}
                  onChange={(e) => setUnit(e.target.value)}
                  placeholder="VD: Bậc / Titer"
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="semi-tol">Sai lệch bậc cho phép (± bậc)</Label>
                <Input
                  id="semi-tol"
                  type="number"
                  min={0}
                  max={3}
                  value={toleranceSteps}
                  onChange={(e) => setToleranceSteps(e.target.value)}
                />
              </div>
            </div>
          </div>
        )}

        {isEdit && (
          <label className="flex items-center gap-2 text-xs font-medium text-foreground">
            <input
              type="checkbox"
              checked={isActive}
              onChange={(e) => setIsActive(e.target.checked)}
              className="size-4 rounded border-input accent-primary"
            />
            Đang sử dụng trong phòng xét nghiệm
          </label>
        )}
      </form>
    </RightDrawer>
  );
}
