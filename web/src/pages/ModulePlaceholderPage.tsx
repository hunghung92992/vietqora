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
  plannedEndpoint: string;
}

export function ModulePlaceholderPage({
  moduleCode,
  title,
  description,
  plannedEndpoint,
}: ModulePlaceholderPageProps) {
  return (
    <div className="space-y-6">
      <div className="flex items-center gap-2">
        <h1 className="text-2xl font-bold tracking-tight text-foreground">{title}</h1>
        <Badge variant="outline" className="font-mono text-xs">
          {moduleCode}
        </Badge>
      </div>

      <Card>
        <CardHeader>
          <div className="flex items-center gap-2 text-primary">
            <Construction className="size-5" aria-hidden="true" />
            <CardTitle>Phân hệ đã sẵn sàng khung định tuyến</CardTitle>
          </div>
          <CardDescription>{description}</CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="rounded-md bg-muted/60 p-3 text-xs text-muted-foreground">
            Nhóm API dự kiến:{" "}
            <code className="font-mono font-semibold text-foreground">
              {plannedEndpoint}
            </code>
          </div>
          <Button asChild variant="outline" size="sm">
            <Link to="/iqc">
              <ArrowLeft className="size-3.5" aria-hidden="true" />
              <span>Quay lại Nội kiểm IQC</span>
            </Link>
          </Button>
        </CardContent>
      </Card>
    </div>
  );
}
