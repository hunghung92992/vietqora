import { useQuery } from "@tanstack/react-query";

import { apiClient } from "@/lib/api";
import {
  DEFAULT_SITE_SETTINGS,
  resolveComplianceFooterVisible,
  type SiteSettings,
} from "@/lib/site-compliance";

export const SITE_SETTINGS_QUERY_KEY = ["public-site-settings"] as const;

export function useSiteSettings() {
  const query = useQuery<SiteSettings>({
    queryKey: SITE_SETTINGS_QUERY_KEY,
    queryFn: () => apiClient.getPublicSiteSettings(),
    staleTime: 60_000,
    retry: false,
  });

  const data = query.data ?? DEFAULT_SITE_SETTINGS;
  return {
    settings: data,
    complianceFooterVisible: resolveComplianceFooterVisible(data),
    isLoading: query.isLoading,
  };
}
