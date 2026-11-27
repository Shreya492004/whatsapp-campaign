import { initials } from "../../utils/format";

interface AvatarProps {
  name: string;
  muted?: boolean;
}

export function Avatar({ name, muted = false }: AvatarProps) {
  return (
    <div className={`avatar${muted ? " avatar-muted" : ""}`} aria-hidden="true">
      {initials(name)}
    </div>
  );
}
