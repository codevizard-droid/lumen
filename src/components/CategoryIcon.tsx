import {
  AppWindow,
  FileText,
  Film,
  Image as ImageIcon,
  Music,
  Package,
} from "lucide-react";

export function CategoryIcon({
  category,
  className,
}: {
  category: string;
  className?: string;
}) {
  switch (category) {
    case "app":
      return <AppWindow className={className} />;
    case "document":
      return <FileText className={className} />;
    case "video":
      return <Film className={className} />;
    case "audio":
      return <Music className={className} />;
    case "image":
      return <ImageIcon className={className} />;
    default:
      return <Package className={className} />;
  }
}
