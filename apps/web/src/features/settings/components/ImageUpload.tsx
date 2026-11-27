import { useState, type ChangeEvent } from "react";
import { Button } from "../../../components/common/Button";
import { IMAGE_TYPES, MAX_IMAGE_BYTES } from "../../../services/settingsService";

interface ImageUploadProps {
  label: string;
  value: string | null;
  disabled?: boolean;
  onChange: (dataUrl: string | null) => void;
}

/** Reads a small image as a data URL. Production uploads go to private object storage via signed URLs. */
export function ImageUpload({ label, value, disabled, onChange }: ImageUploadProps) {
  const [error, setError] = useState<string | null>(null);

  function onFile(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    if (!IMAGE_TYPES.includes(file.type)) return setError("Use a PNG, JPG or WebP image.");
    if (file.size > MAX_IMAGE_BYTES) return setError("Images must be 1 MB or smaller.");
    setError(null);
    const reader = new FileReader();
    reader.onload = () => onChange(String(reader.result));
    reader.readAsDataURL(file);
  }

  return (
    <div className="field">
      <span className="field-label">{label}</span>
      <div className="image-upload">
        <span className="image-preview">{value ? <img src={value} alt="" /> : <span className="muted-note">None</span>}</span>
        {!disabled && (
          <span className="row">
            <label className="btn btn-secondary btn-sm">
              Upload
              <input type="file" accept={IMAGE_TYPES.join(",")} className="visually-hidden" onChange={onFile} />
            </label>
            {value && (
              <Button size="sm" variant="ghost" onClick={() => onChange(null)}>
                Remove
              </Button>
            )}
          </span>
        )}
      </div>
      <span className="field-hint">PNG, JPG or WebP, up to 1 MB. Counts toward your storage.</span>
      {error && <span className="field-error">{error}</span>}
    </div>
  );
}
