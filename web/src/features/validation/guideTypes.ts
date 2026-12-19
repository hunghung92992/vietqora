export type ValidationGuideVideoSource = "NONE" | "URL" | "UPLOAD";

export interface ValidationProtocolGuideDto {
  id: string;
  protocol_code: string;
  section_ref: string;
  sample_prep_title: string;
  principles: string[];
  records_to_keep: string[];
  video_title: string;
  video_duration_hint: string;
  video_source_type: ValidationGuideVideoSource;
  video_url: string | null;
  video_file_id: string | null;
  video_file_name: string | null;
  video_mime_type: string | null;
}

export interface UpdateValidationGuidePayload {
  section_ref: string;
  sample_prep_title: string;
  principles: string[];
  records_to_keep: string[];
  video_title: string;
  video_duration_hint: string;
  video_source_type: ValidationGuideVideoSource;
  video_url: string | null;
  video_file_id: string | null;
}

export interface ResetValidationGuideResponse {
  protocol_code: string;
  restored_default: boolean;
}
