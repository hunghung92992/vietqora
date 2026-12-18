import { ErrorBoundary } from "@/components/ui/error-boundary";
import { KnowledgePortalView } from "./KnowledgePortalView";
import type { ModuleCode } from "./types";

function Page({ moduleCode }: { moduleCode: ModuleCode }) {
  return (
    <ErrorBoundary>
      <KnowledgePortalView key={moduleCode} moduleCode={moduleCode} />
    </ErrorBoundary>
  );
}

export const SlidesPage = () => <Page moduleCode="MOD-005" />;
export const TestLibraryPage = () => <Page moduleCode="MOD-006" />;
export const Simulation3dPage = () => <Page moduleCode="MOD-007" />;
export const RegulationsPage = () => <Page moduleCode="MOD-008" />;
export const NewsPage = () => <Page moduleCode="MOD-009" />;
export const ArticlesPage = () => <Page moduleCode="MOD-010" />;
