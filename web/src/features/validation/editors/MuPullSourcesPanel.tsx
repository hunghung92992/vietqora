import { Badge } from "@/components/ui/badge";
import type { MuPullResponse } from "../types";
import { fmtNum, fmtPct, translateWarning } from "../utils";

export function MuPullSourcesPanel({ data }: { data: MuPullResponse }) {
  return (
    <div className="space-y-3 rounded-md border border-border bg-background/60 p-3 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="font-semibold text-foreground tabular-nums">
          Dữ liệu nguồn đã kéo ({data.from_date} – {data.to_date})
        </span>
        <div className="flex flex-wrap gap-1.5">
          <Badge variant="outline" className="tabular-nums">
            u_Rw ({data.unit_mode === "PERCENT" ? "%" : "Tuyệt đối"}): {fmtNum(data.u_rw, 4)}
          </Badge>
          <Badge variant="outline" className="tabular-nums">
            u_bias: {fmtNum(data.u_bias, 4)}
          </Badge>
        </div>
      </div>

      {data.iqc_groups.length > 0 ? (
        <div className="space-y-1">
          <p className="font-medium text-foreground">
            1. Chuỗi lô Nội kiểm IQC ({data.iqc_n_points} điểm)
          </p>
          <div className="clinical-table-wrap" tabIndex={0}>
            <table className="clinical-table">
              <caption className="sr-only">Các lô IQC đã kéo tính u_Rw</caption>
              <thead>
                <tr>
                  <th scope="col">Số lô QC</th>
                  <th scope="col" className="num-col">Mức</th>
                  <th scope="col" className="num-col">Số điểm (n)</th>
                  <th scope="col" className="num-col">Mean</th>
                  <th scope="col" className="num-col">SD</th>
                  <th scope="col" className="num-col">CV%</th>
                </tr>
              </thead>
              <tbody>
                {data.iqc_groups.map((grp) => (
                  <tr key={`${grp.qc_lot_id}-${grp.level_no}`}>
                    <th scope="row" className="font-medium">{grp.lot_number}</th>
                    <td className="num-col">L{grp.level_no}</td>
                    <td className="num-col">{grp.n}</td>
                    <td className="num-col">{fmtNum(grp.mean, 3)}</td>
                    <td className="num-col">{fmtNum(grp.sd, 4)}</td>
                    <td className="num-col">{fmtPct(grp.cv_pct)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ) : (
        <p className="text-muted-foreground">Không tìm thấy nhóm lô IQC phù hợp trong kỳ.</p>
      )}

      {data.eqa_sources.length > 0 ? (
        <div className="space-y-1">
          <p className="font-medium text-foreground">
            2. Nguồn Ngoại kiểm EQA hợp lệ ({data.eqa_n_points} mẫu — đã loại hoàn toàn đợt VOID)
          </p>
          <div className="clinical-table-wrap" tabIndex={0}>
            <table className="clinical-table">
              <caption className="sr-only">Các kết quả Ngoại kiểm EQA đã kéo tính u_bias</caption>
              <thead>
                <tr>
                  <th scope="col">Đợt EQA</th>
                  <th scope="col">Mẫu</th>
                  <th scope="col" className="num-col">KQ Lab</th>
                  <th scope="col" className="num-col">Giá trị đích</th>
                  <th scope="col" className="num-col">Độ chệch</th>
                  <th scope="col" className="num-col">u_bias</th>
                </tr>
              </thead>
              <tbody>
                {data.eqa_sources.map((src) => (
                  <tr key={src.result_id}>
                    <th scope="row" className="font-medium">{src.round_code}</th>
                    <td>{src.sample_code}</td>
                    <td className="num-col">{fmtNum(src.lab_value, 3)}</td>
                    <td className="num-col">{fmtNum(src.reference_value, 3)}</td>
                    <td className="num-col">
                      {data.unit_mode === "PERCENT" ? fmtPct(src.bias_pct) : fmtNum(src.bias_abs, 4)}
                    </td>
                    <td className="num-col">{fmtNum(src.u_bias, 4)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ) : (
        <p className="text-muted-foreground">
          Không tìm thấy kết quả Ngoại kiểm EQA ở trạng thái Đánh giá/Đã khóa trong kỳ.
        </p>
      )}

      {data.warnings.length > 0 ? (
        <ul className="list-disc space-y-0.5 pl-4 text-amber-900">
          {data.warnings.map((w) => (
            <li key={w}>{translateWarning(w)}</li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
