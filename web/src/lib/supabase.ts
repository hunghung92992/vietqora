import { createClient, type SupabaseClient } from "@supabase/supabase-js";

const supabaseUrl =
  import.meta.env.VITE_SUPABASE_URL?.trim() || "http://127.0.0.1:54321";
const supabaseAnonKey = import.meta.env.VITE_SUPABASE_ANON_KEY?.trim() || "";

/**
 * Kiểm tra xem biến môi trường Supabase đã được cấu hình thực tế hay chưa.
 * Dùng một placeholder key hợp lệ về định dạng khi chưa thiết lập `.env`
 * để tránh crash lúc khởi động ứng dụng.
 */
export const isSupabaseConfigured =
  Boolean(import.meta.env.VITE_SUPABASE_URL?.trim()) &&
  Boolean(supabaseAnonKey) &&
  supabaseAnonKey !== "your_supabase_anon_key";

export const supabase: SupabaseClient = createClient(
  supabaseUrl,
  supabaseAnonKey || "public-anon-key-placeholder",
  {
    auth: {
      persistSession: true,
      autoRefreshToken: true,
      detectSessionInUrl: true,
    },
  },
);
