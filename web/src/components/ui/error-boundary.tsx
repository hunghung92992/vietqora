"use client";
import { Component, type ReactNode, type ErrorInfo } from "react";
import { AlertTriangle, RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";

interface Props {
  fallback?: ReactNode;
  children: ReactNode;
  onError?: (error: Error, errorInfo: ErrorInfo) => void;
}

interface State {
  hasError: boolean;
  error: Error | null;
}

export class ErrorBoundary extends Component<Props, State> {
  state: State = { hasError: false, error: null };

  static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error };
  }

  componentDidCatch(error: Error, errorInfo: ErrorInfo): void {
    console.error("ErrorBoundary caught an error:", error, errorInfo);
    this.props.onError?.(error, errorInfo);
  }

  private handleRetry = (): void => {
    this.setState({ hasError: false, error: null });
  };

  render(): ReactNode {
    if (this.state.hasError) {
      if (this.props.fallback) {
        return this.props.fallback;
      }

      return (
        <Card className="border-destructive/50 bg-destructive/5">
          <CardContent className="p-4">
            <div className="flex items-center gap-2 text-destructive">
              <AlertTriangle className="size-5 shrink-0" aria-hidden="true" />
              <h3 className="text-sm font-semibold">Không thể tải phân khu này</h3>
            </div>
            <p className="mt-2 text-sm text-muted-foreground">
              Đã xảy ra lỗi khi tải nội dung. Vui lòng thử tải lại.
              {this.state.error && (
                <span className="ml-2 font-mono text-xs text-muted-foreground/70">
                  ({this.state.error.message})
                </span>
              )}
            </p>
            <div className="mt-3">
              <Button variant="outline" size="sm" onClick={this.handleRetry}>
                <RefreshCw className="size-3.5 mr-1.5" aria-hidden="true" />
                Thử lại
              </Button>
            </div>
          </CardContent>
        </Card>
      );
    }

    return this.props.children;
  }
}