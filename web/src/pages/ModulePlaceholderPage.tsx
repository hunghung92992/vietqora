import { Link } from "react-router-dom";
import { ArrowLeft, Construction } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";

interface ModulePlaceholderPageProps {
  moduleCode: string;
  title: string;
  description: string;
  phase: string;
  plannedEndpoint: string;
}

export function ModulePlaceholderPage({
  moduleCode,
  title,
  description,
  phase,
  plannedEndpoint,
}: ModulePlaceholderPageProps) {
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2 border-b border-border pb-4">
        <h1 className="text-lg font-bold tracking-tight text-foreground">
          {title}
        </h1>
        <Badge variant="outline" className="font-mono text-[10px]">
          {moduleCode}
        </Badge>
        <Badge variant="secondary">{phase}</Badge>
      </div>

      <Card>
        <CardHeader>
          <div className="flex items-center gap-2 text-primary">
            <Construction className="size-4" aria-hidden="true" />
            <CardTitle>Phân hệ đã sẵn sàng định tuyến (v3.0-RS)</CardTitle>
          </div>
          <CardDescription>{description}</CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="rounded-md border border-border bg-background px-3 py-2.5 text-xs text-muted-foreground">
            Hợp đồng API dự kiến:{" "}
            <code className="font-mono font-semibold text-foreground">
              {plannedEndpoint}
            </code>
          </div>
          <Button asChild variant="outline" size="sm">
            <Link to="/dashboard">
              <ArrowLeft className="size-3.5" aria-hidden="true" />
              <span>Quay về Tổng quan</span>
            </Link>
          </Button>
        </CardContent>
      </Card>
    </div>
  );
}
