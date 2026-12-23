import * as React from "react";
import { useMutation } from "@tanstack/react-query";
import { AlertCircle, Loader2, Save } from "lucide-react";

import {
  DEVICE_STATUS_META,
  EQUIPMENT_GROUP_META,
  LAB_DEPARTMENTS,
  LIS_PROTOCOL_LABELS,
} from "@/features/equipment-inventory/constants";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import type {
  CreateEquipmentRequest,
  DeviceStatus,
  EquipmentConnectionConfig,
  EquipmentDto,
  EquipmentGroupType,
  LisProtocol,
  UpdateEquipmentRequest,
} from "@/lib/types";

interface EquipmentFormDrawerProps {
  open: boolean;
  editing: EquipmentDto | null;
  onClose: () => void;
  onSaved: (message: string) => void;
}

type ConnMode = EquipmentConnectionConfig["type"];

export function EquipmentFormDrawer({
  open,
  editing,
  onClose,
  onSaved,
}: EquipmentFormDrawerProps) {
  const { hasFlag } = useAuth();
  const canManageLis = hasFlag("MANAGE_LIS_BRIDGE_SANDBOX");
  const [code, setCode] = React.useState("");
  const [name, setName] = React.useState("");
  const [department, setDepartment] = React.useState("BIOCHEMISTRY");
  const [groupType, setGroupType] = React.useState<EquipmentGroupType>("MAIN_ANALYZER");
  const [model, setModel] = React.useState("");
  const [serialNumber, setSerialNumber] = React.useState("");
  const [manufacturer, setManufacturer] = React.useState("");
  const [countryOfOrigin, setCountryOfOrigin] = React.useState("");
  const [commissionedDate, setCommissionedDate] = React.useState("");
  const [operatingRange, setOperatingRange] = React.useState("");
  const [managerName, setManagerName] = React.useState("");
  const [managerPhone, setManagerPhone] = React.useState("");
  const [managingUnit, setManagingUnit] = React.useState("");
  const [requiresCalibration, setRequiresCalibration] = React.useState(false);
  const [calIntervalMonths, setCalIntervalMonths] = React.useState("12");
  const [protocol, setProtocol] = React.useState<LisProtocol>("NONE");
  const [connMode, setConnMode] = React.useState<ConnMode>("NONE");
  const [tcpIp, setTcpIp] = React.useState("");
  const [tcpPort, setTcpPort] = React.useState("5000");
  const [serialPort, setSerialPort] = React.useState("COM1");
  const [baudRate, setBaudRate] = React.useState("9600");
  const [dataBits, setDataBits] = React.useState("8");
  const [parity, setParity] = React.useState("N");
  const [filePath, setFilePath] = React.useState("");
  const [maintInterval, setMaintInterval] = React.useState("90");
  const [lastMaintDate, setLastMaintDate] = React.useState("");
  const [nextCalDate, setNextCalDate] = React.useState("");
  const [status, setStatus] = React.useState<DeviceStatus>("ACTIVE");
  const [formError, setFormError] = React.useState<string | null>(null);

  React.useEffect(() => {
    if (!open) return;
    setFormError(null);
    if (editing) {
      setCode(editing.code);
      setName(editing.name);
      setDepartment(editing.department || "GENERAL");
      setGroupType(editing.group_type);
      setModel(editing.model);
      setSerialNumber(editing.serial_number ?? "");
      setManufacturer(editing.manufacturer ?? "");
      setCountryOfOrigin(editing.country_of_origin ?? "");
      setCommissionedDate(editing.commissioned_date ?? "");
      setOperatingRange(editing.operating_range ?? "");
      setManagerName(editing.manager_name ?? "");
      setManagerPhone(editing.manager_phone ?? "");
      setManagingUnit(editing.qtql014_meta?.managing_unit ?? "");
      setRequiresCalibration(Boolean(editing.requires_calibration));
      setCalIntervalMonths(
        editing.calibration_interval_months !== null &&
          editing.calibration_interval_months !== undefined
          ? String(editing.calibration_interval_months)
          : "12",
      );
      setProtocol(editing.protocol);
      setConnMode(editing.connection_config.type);
      if (editing.connection_config.type === "TCP_IP") {
        setTcpIp(editing.connection_config.ip);
        setTcpPort(String(editing.connection_config.port));
      } else {
        setTcpIp("");
        setTcpPort("5000");
      }
      if (editing.connection_config.type === "SERIAL") {
        setSerialPort(editing.connection_config.port_name);
        setBaudRate(String(editing.connection_config.baud_rate));
        setDataBits(String(editing.connection_config.data_bits));
        const pNorm = editing.connection_config.parity.toUpperCase();
        setParity(pNorm === "EVEN" ? "E" : pNorm === "ODD" ? "O" : pNorm === "NONE" ? "N" : pNorm);
      } else {
        setSerialPort("COM1");
        setBaudRate("9600");
        setDataBits("8");
        setParity("N");
      }
      if (editing.connection_config.type === "FILE") {
        setFilePath(editing.connection_config.path);
      } else {
        setFilePath("");
      }
      setMaintInterval(String(editing.maintenance_interval_days));
      setLastMaintDate(editing.last_maintenance_date ?? "");
      setNextCalDate(editing.next_calibration_date ?? "");
      setStatus(editing.status);
    } else {
      setCode("");
      setName("");
      setDepartment("BIOCHEMISTRY");
      setGroupType("MAIN_ANALYZER");
      setModel("");
      setSerialNumber("");
      setManufacturer("");
      setCountryOfOrigin("");
      setCommissionedDate("");
      setOperatingRange("");
      setManagerName("");
      setManagerPhone("");
      setManagingUnit("");
      setRequiresCalibration(false);
      setCalIntervalMonths("12");
      setProtocol("NONE");
      setConnMode("NONE");
      setTcpIp("");
      setTcpPort("5000");
      setSerialPort("COM1");
      setBaudRate("9600");
      setDataBits("8");
      setParity("N");
      setFilePath("");
      setMaintInterval("90");
      setLastMaintDate("");
      setNextCalDate("");
      setStatus("ACTIVE");
    }
  }, [open, editing]);

  const mutation = useMutation({
    mutationFn: async () => {
      const interval = Number.parseInt(maintInterval, 10);
      if (Number.isNaN(interval) || interval < 0 || interval > 3650) {
        throw new Error("Chu kỳ bảo trì định kỳ phải từ 0 đến 3650 ngày.");
      }

      if (groupType === "MEASURING_TOOL" && !serialNumber.trim()) {
        throw new Error(
          "Dụng cụ đo (Pipette, nhiệt kế chuẩn…) bắt buộc có Số Serial định danh riêng (quy tắc 1 dụng cụ = 1 dòng).",
        );
      }

      let connectionConfig: EquipmentConnectionConfig = { type: "NONE" };
      if (connMode === "TCP_IP") {
        const port = Number.parseInt(tcpPort, 10);
        if (!tcpIp.trim() || Number.isNaN(port) || port < 1 || port > 65535) {
          throw new Error("Vui lòng nhập địa chỉ IP/Hostname và cổng TCP hợp lệ (1..65535).");
        }
        if (protocol === "NONE") {
          throw new Error("Vui lòng chọn giao thức LIS khi bật kết nối TCP/IP.");
        }
        connectionConfig = { type: "TCP_IP", ip: tcpIp.trim(), port };
      } else if (connMode === "SERIAL") {
        const baud = Number.parseInt(baudRate, 10);
        const bits = Number.parseInt(dataBits, 10);
        if (!serialPort.trim()) {
          throw new Error("Vui lòng nhập tên cổng COM / RS-232 (ví dụ: COM1 hoặc /dev/ttyUSB0).");
        }
        if (protocol === "NONE") {
          throw new Error("Vui lòng chọn giao thức LIS khi bật kết nối COM / RS-232.");
        }
        connectionConfig = {
          type: "SERIAL",
          port_name: serialPort.trim(),
          baud_rate: baud,
          data_bits: bits,
          parity,
        };
      } else if (connMode === "FILE") {
        if (!filePath.trim()) {
          throw new Error("Vui lòng nhập đường dẫn thư mục File Drop.");
        }
        if (protocol === "NONE") {
          throw new Error("Vui lòng chọn giao thức LIS khi bật kết nối File Drop.");
        }
        connectionConfig = { type: "FILE", path: filePath.trim() };
      }

      const calMonthsParsed =
        requiresCalibration && calIntervalMonths.trim() !== ""
          ? Number.parseInt(calIntervalMonths, 10)
          : null;
      if (
        calMonthsParsed !== null &&
        (Number.isNaN(calMonthsParsed) || calMonthsParsed < 0 || calMonthsParsed > 120)
      ) {
        throw new Error("Chu kỳ hiệu chuẩn phải từ 0 đến 120 tháng.");
      }

      const qtql014Meta = managingUnit.trim()
        ? { managing_unit: managingUnit.trim() }
        : undefined;

      if (editing) {
        const payload: UpdateEquipmentRequest = {
          name: name.trim(),
          department,
          group_type: groupType,
          model: model.trim(),
          serial_number: serialNumber.trim() ? serialNumber.trim() : null,
          manufacturer: manufacturer.trim() ? manufacturer.trim() : null,
          country_of_origin: countryOfOrigin.trim() ? countryOfOrigin.trim() : null,
          commissioned_date: commissionedDate || null,
          operating_range: operatingRange.trim() ? operatingRange.trim() : null,
          manager_name: managerName.trim() ? managerName.trim() : null,
          manager_phone: managerPhone.trim() ? managerPhone.trim() : null,
          requires_calibration: requiresCalibration,
          calibration_interval_months: calMonthsParsed,
          ...(qtql014Meta ? { qtql014_meta: qtql014Meta } : {}),
          ...(canManageLis
            ? { protocol, connection_config: connectionConfig }
            : {}),
          maintenance_interval_days: interval,
          last_maintenance_date: lastMaintDate || null,
          next_calibration_date: nextCalDate || null,
          status,
        };
        return apiClient.updateEquipment(editing.id, payload);
      }

      const payload: CreateEquipmentRequest = {
        code: code.trim(),
        name: name.trim(),
        department,
        group_type: groupType,
        model: model.trim(),
        serial_number: serialNumber.trim() ? serialNumber.trim() : null,
        manufacturer: manufacturer.trim() ? manufacturer.trim() : null,
        country_of_origin: countryOfOrigin.trim() ? countryOfOrigin.trim() : null,
        commissioned_date: commissionedDate || null,
        operating_range: operatingRange.trim() ? operatingRange.trim() : null,
        manager_name: managerName.trim() ? managerName.trim() : null,
        manager_phone: managerPhone.trim() ? managerPhone.trim() : null,
        requires_calibration: requiresCalibration,
        calibration_interval_months: calMonthsParsed,
        ...(qtql014Meta ? { qtql014_meta: qtql014Meta } : {}),
        protocol: canManageLis ? protocol : "NONE",
        connection_config: canManageLis ? connectionConfig : { type: "NONE" },
        maintenance_interval_days: interval,
        last_maintenance_date: lastMaintDate || null,
        next_calibration_date: nextCalDate || null,
        status,
      };
      return apiClient.createEquipment(payload);
    },
    onSuccess: (saved) => {
      onSaved(
        editing
          ? `Đã cập nhật thiết bị ${saved.code} — ${saved.name}.`
          : `Đã thêm mới thiết bị ${saved.code} — ${saved.name}.`,
      );
      onClose();
    },
    onError: (err) => {
      setFormError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể lưu thông tin thiết bị.",
      );
    },
  });

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);
    mutation.mutate();
  };

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={editing ? `Cập nhật thiết bị · ${editing.code}` : "Thêm thiết bị / Dụng cụ đo"}
      description="Quy chuẩn 2429-BYT & ISO 15189: mỗi máy phân tích hoặc dụng cụ đo định danh bằng 1 mã riêng biệt."
      badge={
        editing ? (
          <Badge variant={DEVICE_STATUS_META[editing.status].variant}>
            {DEVICE_STATUS_META[editing.status].label}
          </Badge>
        ) : undefined
      }
      footer={
        <>
          <Button type="button" variant="outline" onClick={onClose} disabled={mutation.isPending}>
            Hủy
          </Button>
          <Button type="submit" form="mod014-equipment-form" disabled={mutation.isPending}>
            {mutation.isPending ? (
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            ) : (
              <Save className="size-4" aria-hidden="true" />
            )}
            {editing ? "Lưu thay đổi" : "Tạo thiết bị"}
          </Button>
        </>
      }
    >
      <form id="mod014-equipment-form" onSubmit={handleSubmit} className="space-y-5">
        {formError && (
          <Alert variant="destructive">
            <AlertCircle className="size-4" />
            <AlertTitle>Không thể lưu thiết bị</AlertTitle>
            <AlertDescription>{formError}</AlertDescription>
          </Alert>
        )}

        {/* Nhóm 1: Thông tin định danh */}
        <section className="space-y-3">
          <h3 className="text-xs font-semibold text-muted-foreground">
            Thông tin định danh & phân nhóm
          </h3>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="eq-code">
                Mã thiết bị <span className="text-destructive">*</span>
              </Label>
              <Input
                id="eq-code"
                value={code}
                onChange={(e) => setCode(e.target.value)}
                placeholder="VD: HH-01, SH-01, LT-01 hoặc PIP-100-01"
                required
                disabled={Boolean(editing)}
                maxLength={64}
              />
              {!editing && (
                <div className="flex flex-wrap items-center gap-1 pt-0.5">
                  <span className="text-[10px] text-muted-foreground">Gợi ý mã (Mục 5.2.3):</span>
                  {["HH-01", "SH-01", "LT-01", "NT-01", "TL-01", "MT-01", "IO-01", "A1C-01"].map(
                    (prefix) => (
                      <button
                        key={prefix}
                        type="button"
                        onClick={() => setCode(prefix)}
                        className="rounded border border-border bg-muted/40 px-1.5 py-0.5 font-mono text-[10px] text-foreground hover:bg-muted"
                      >
                        {prefix}
                      </button>
                    ),
                  )}
                </div>
              )}
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-group">
                Nhóm thiết bị <span className="text-destructive">*</span>
              </Label>
              <Select
                id="eq-group"
                value={groupType}
                onChange={(e) => setGroupType(e.target.value as EquipmentGroupType)}
              >
                {(Object.keys(EQUIPMENT_GROUP_META) as EquipmentGroupType[]).map((g) => (
                  <option key={g} value={g}>
                    {EQUIPMENT_GROUP_META[g].label}
                  </option>
                ))}
              </Select>
            </div>
            <div className="space-y-1.5 sm:col-span-2">
              <Label htmlFor="eq-name">
                Tên thiết bị / dụng cụ đo <span className="text-destructive">*</span>
              </Label>
              <Input
                id="eq-name"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="VD: Máy sinh hóa tự động Beckman Coulter AU680"
                required
                maxLength={200}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-model">
                Model / Hãng <span className="text-destructive">*</span>
              </Label>
              <Input
                id="eq-model"
                value={model}
                onChange={(e) => setModel(e.target.value)}
                placeholder="VD: AU680 / Eppendorf Research Plus"
                required
                maxLength={128}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-serial">
                Số Serial{" "}
                {groupType === "MEASURING_TOOL" ? (
                  <span className="text-destructive">* (Bắt buộc)</span>
                ) : (
                  <span className="text-muted-foreground">(Khuyến nghị)</span>
                )}
              </Label>
              <Input
                id="eq-serial"
                value={serialNumber}
                onChange={(e) => setSerialNumber(e.target.value)}
                placeholder="VD: SN-2026-00981"
                required={groupType === "MEASURING_TOOL"}
                maxLength={128}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-dept">Khoa / Bộ phận xét nghiệm</Label>
              <Select
                id="eq-dept"
                value={department}
                onChange={(e) => setDepartment(e.target.value)}
              >
                {!LAB_DEPARTMENTS.some((d) => d.code === department) && department && (
                  <option value={department}>{department}</option>
                )}
                {LAB_DEPARTMENTS.map((d) => (
                  <option key={d.code} value={d.code}>
                    {d.label}
                  </option>
                ))}
              </Select>
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-status">Trạng thái vận hành</Label>
              <Select
                id="eq-status"
                value={status}
                onChange={(e) => setStatus(e.target.value as DeviceStatus)}
              >
                {(Object.keys(DEVICE_STATUS_META) as DeviceStatus[]).map((st) => (
                  <option key={st} value={st}>
                    {DEVICE_STATUS_META[st].label}
                  </option>
                ))}
              </Select>
            </div>
          </div>
        </section>

        {/* Nhóm 1b: Hồ sơ quản lý theo quy trình XN.QTQL.014 v2.0 (Nhãn 1, BM.04, BM.07, BM.09, BM.10) */}
        <section className="space-y-3 rounded-md border border-border bg-card p-3.5">
          <div>
            <h3 className="text-xs font-semibold text-foreground">
              Hồ sơ quản lý thiết bị (XN.QTQL.014 v2.0)
            </h3>
            <p className="text-xs text-muted-foreground">
              Thông tin nguồn gốc, người quản lý và dải sử dụng phục vụ in 3 Nhãn thiết bị và xuất BM.04, BM.07, BM.09, BM.10.
            </p>
          </div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="eq-manufacturer">Hãng sản xuất</Label>
              <Input
                id="eq-manufacturer"
                value={manufacturer}
                onChange={(e) => setManufacturer(e.target.value)}
                placeholder="VD: Roche / Sysmex / Eppendorf"
                maxLength={150}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-country">Nước sản xuất</Label>
              <Input
                id="eq-country"
                value={countryOfOrigin}
                onChange={(e) => setCountryOfOrigin(e.target.value)}
                placeholder="VD: Nhật Bản / Đức / Mỹ"
                maxLength={100}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-commissioned">Ngày đưa vào sử dụng</Label>
              <Input
                id="eq-commissioned"
                type="date"
                value={commissionedDate}
                onChange={(e) => setCommissionedDate(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-operating-range">Giới hạn thường dùng</Label>
              <Input
                id="eq-operating-range"
                value={operatingRange}
                onChange={(e) => setOperatingRange(e.target.value)}
                placeholder="VD: 2–8°C hoặc 10–100 µL"
                maxLength={200}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-manager-name">Người quản lý TTB (in trên Nhãn 1)</Label>
              <Input
                id="eq-manager-name"
                value={managerName}
                onChange={(e) => setManagerName(e.target.value)}
                placeholder="VD: KS. Nguyễn Văn A"
                maxLength={120}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-manager-phone">ĐT liên lạc người QL-TTB</Label>
              <Input
                id="eq-manager-phone"
                value={managerPhone}
                onChange={(e) => setManagerPhone(e.target.value)}
                placeholder="VD: 0909-123-456"
                maxLength={32}
              />
            </div>
            <div className="space-y-1.5 sm:col-span-2">
              <Label htmlFor="eq-managing-unit">Đơn vị quản lý (BM.10)</Label>
              <Input
                id="eq-managing-unit"
                value={managingUnit}
                onChange={(e) => setManagingUnit(e.target.value)}
                placeholder="Mặc định: Khoa Xét nghiệm"
                maxLength={120}
              />
            </div>
          </div>
        </section>

        {/* Nhóm 2: Cấu hình kết nối LIS (chỉ hiện khi có cờ MANAGE_LIS_BRIDGE_SANDBOX) */}
        {canManageLis && (
        <section className="space-y-3 rounded-md border border-border bg-muted/30 p-3.5">
          <div>
            <h3 className="text-xs font-semibold text-foreground">
              Cấu hình kết nối LIS / Edge Bridge
            </h3>
            <p className="text-xs text-muted-foreground">
              Chọn giao thức và kênh truyền (TCP/IP, COM RS-232 hoặc File Drop) để sẵn sàng liên thông MOD-013.
            </p>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="eq-conn-mode">Kênh kết nối</Label>
              <Select
                id="eq-conn-mode"
                value={connMode}
                onChange={(e) => {
                  const next = e.target.value as ConnMode;
                  setConnMode(next);
                  if (next !== "NONE" && protocol === "NONE") {
                    setProtocol("ASTM_1394");
                  }
                  if (next === "NONE") {
                    setProtocol("NONE");
                  }
                }}
              >
                <option value="NONE">Không kết nối (Nhập thủ công)</option>
                <option value="TCP_IP">TCP / IP (Mạng LAN)</option>
                <option value="SERIAL">Cổng nối tiếp COM / RS-232</option>
                <option value="FILE">File Drop (Thư mục chia sẻ)</option>
              </Select>
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-protocol">Giao thức LIS</Label>
              <Select
                id="eq-protocol"
                value={protocol}
                onChange={(e) => setProtocol(e.target.value as LisProtocol)}
              >
                {(Object.keys(LIS_PROTOCOL_LABELS) as LisProtocol[]).map((p) => (
                  <option key={p} value={p}>
                    {LIS_PROTOCOL_LABELS[p]}
                  </option>
                ))}
              </Select>
            </div>
          </div>

          {connMode === "TCP_IP" && (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <div className="space-y-1.5 sm:col-span-2">
                <Label htmlFor="eq-tcp-ip">
                  Địa chỉ IP / Hostname <span className="text-destructive">*</span>
                </Label>
                <Input
                  id="eq-tcp-ip"
                  value={tcpIp}
                  onChange={(e) => setTcpIp(e.target.value)}
                  placeholder="VD: 192.168.10.50"
                  required
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="eq-tcp-port">
                  Cổng TCP <span className="text-destructive">*</span>
                </Label>
                <Input
                  id="eq-tcp-port"
                  type="number"
                  min={1}
                  max={65535}
                  value={tcpPort}
                  onChange={(e) => setTcpPort(e.target.value)}
                  required
                />
              </div>
            </div>
          )}

          {connMode === "SERIAL" && (
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              <div className="space-y-1.5">
                <Label htmlFor="eq-serial-port">Cổng COM</Label>
                <Input
                  id="eq-serial-port"
                  value={serialPort}
                  onChange={(e) => setSerialPort(e.target.value)}
                  placeholder="COM1"
                  required
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="eq-baud">Baud rate</Label>
                <Select
                  id="eq-baud"
                  value={baudRate}
                  onChange={(e) => setBaudRate(e.target.value)}
                >
                  {[1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200].map((b) => (
                    <option key={b} value={b}>
                      {b}
                    </option>
                  ))}
                </Select>
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="eq-databits">Data bits</Label>
                <Select
                  id="eq-databits"
                  value={dataBits}
                  onChange={(e) => setDataBits(e.target.value)}
                >
                  {[5, 6, 7, 8].map((b) => (
                    <option key={b} value={b}>
                      {b}
                    </option>
                  ))}
                </Select>
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="eq-parity">Parity</Label>
                <Select
                  id="eq-parity"
                  value={parity}
                  onChange={(e) => setParity(e.target.value)}
                >
                  <option value="N">None (N)</option>
                  <option value="E">Even (E)</option>
                  <option value="O">Odd (O)</option>
                </Select>
              </div>
            </div>
          )}

          {connMode === "FILE" && (
            <div className="space-y-1.5">
              <Label htmlFor="eq-file-path">
                Đường dẫn thư mục File Drop <span className="text-destructive">*</span>
              </Label>
              <Input
                id="eq-file-path"
                value={filePath}
                onChange={(e) => setFilePath(e.target.value)}
                placeholder="VD: C:\LIS_OUT\AU680 hoặc /var/lis/drop"
                required
              />
            </div>
          )}
        </section>
        )}

        {/* Nhóm 3: Lịch bảo trì & hiệu chuẩn */}
        <section className="space-y-3">
          <h3 className="text-xs font-semibold text-muted-foreground">
            Chu kỳ bảo trì & hạn hiệu chuẩn / kiểm định (BM.06 & BM.07)
          </h3>
          <div className="flex flex-wrap items-center gap-4">
            <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-foreground">
              <input
                type="checkbox"
                checked={requiresCalibration}
                onChange={(e) => setRequiresCalibration(e.target.checked)}
                className="size-4 accent-primary"
              />
              <span>Thuộc danh mục cần hiệu chuẩn định kỳ (BM.07)</span>
            </label>
            {requiresCalibration && (
              <div className="flex items-center gap-2">
                <Label htmlFor="eq-cal-months" className="text-xs whitespace-nowrap">
                  Chu kỳ HC (tháng):
                </Label>
                <Input
                  id="eq-cal-months"
                  type="number"
                  min={0}
                  max={120}
                  value={calIntervalMonths}
                  onChange={(e) => setCalIntervalMonths(e.target.value)}
                  className="h-8 w-20 text-xs tabular-nums"
                />
              </div>
            )}
          </div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div className="space-y-1.5">
              <Label htmlFor="eq-maint-interval">Chu kỳ bảo trì (ngày)</Label>
              <Input
                id="eq-maint-interval"
                type="number"
                min={0}
                max={3650}
                value={maintInterval}
                onChange={(e) => setMaintInterval(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-last-maint">Bảo trì gần nhất</Label>
              <Input
                id="eq-last-maint"
                type="date"
                value={lastMaintDate}
                onChange={(e) => setLastMaintDate(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="eq-next-cal">Hạn hiệu chuẩn tiếp theo</Label>
              <Input
                id="eq-next-cal"
                type="date"
                value={nextCalDate}
                onChange={(e) => setNextCalDate(e.target.value)}
              />
            </div>
          </div>
        </section>
      </form>
    </RightDrawer>
  );
}
