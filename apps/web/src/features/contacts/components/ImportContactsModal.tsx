import { useState, type ChangeEvent } from "react";
import { Button } from "../../../components/common/Button";
import { Checkbox, TextField } from "../../../components/common/Fields";
import { Modal } from "../../../components/common/Modal";
import { errorMessage } from "../../../hooks/useAction";
import { contactsService } from "../../../services/contactsService";
import type { ImportResult, ImportRow } from "../../../types/contacts";
import type { Actor } from "../../../types/team";
import { downloadFile } from "../../../utils/csv";

interface ImportContactsModalProps {
  actor: Actor;
  open: boolean;
  onClose: () => void;
  onImported: (result: ImportResult) => void;
}

const SAMPLE = "name,phone,email,tags\nRiya Sen,+91 98200 11122,riya@example.com,Lead;Newsletter\nAmit Roy,+91 98200 33344,,Customer\n";
const MAX_BYTES = 5 * 1024 * 1024;

export function ImportContactsModal(props: ImportContactsModalProps) {
  return (
    <Modal open={props.open} title="Import contacts from CSV" description="Columns: name, phone (with country code), email, tags (separate with ;)." onClose={props.onClose} variant="wide">
      <ImportFlow {...props} />
    </Modal>
  );
}

function ImportFlow({ actor, onClose, onImported }: ImportContactsModalProps) {
  const [rows, setRows] = useState<ImportRow[] | null>(null);
  const [fileName, setFileName] = useState("");
  const [fileBytes, setFileBytes] = useState(0);
  const [source, setSource] = useState("");
  const [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function onFile(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    setError(null);
    if (!/\.csv$/i.test(file.name)) return setError("Choose a .csv file.");
    if (file.size > MAX_BYTES) return setError("Files must be 5 MB or smaller.");
    setBusy(true);
    try {
      setRows(await contactsService.previewImport(actor, await file.text()));
      setFileName(file.name);
      setFileBytes(file.size);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  async function runImport() {
    if (!rows) return;
    if (!source.trim()) return setError("Say where these contacts gave consent.");
    setBusy(true);
    try {
      onImported(await contactsService.importRows(actor, rows, source.trim(), fileBytes));
      onClose();
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  }

  const valid = rows?.filter((r) => !r.problem).length ?? 0;

  return (
    <div className="form">
      {!rows ? (
        <>
          <label className="dropzone">
            <input type="file" accept=".csv,text/csv" onChange={onFile} disabled={busy} data-autofocus />
            <span className="dropzone-title">{busy ? "Checking file…" : "Choose a CSV file"}</span>
            <span className="muted-note">Up to 5 MB. Duplicates are matched by phone number.</span>
          </label>
          <Button variant="ghost" icon="download" onClick={() => downloadFile("zenvora-contacts-sample.csv", SAMPLE)}>
            Download sample CSV
          </Button>
        </>
      ) : (
        <>
          <p className="step-copy">
            <strong>{fileName}</strong>: {valid} ready to import, {rows.length - valid} will be skipped.
          </p>
          <div className="table-wrap preview-table">
            <table className="data-table">
              <thead>
                <tr>
                  <th scope="col">Row</th>
                  <th scope="col">Name</th>
                  <th scope="col">Phone</th>
                  <th scope="col">Tags</th>
                  <th scope="col">Result</th>
                </tr>
              </thead>
              <tbody>
                {rows.slice(0, 50).map((r) => (
                  <tr key={r.line} className={r.problem ? "row-muted" : undefined}>
                    <td>{r.line}</td>
                    <td>{r.name || "—"}</td>
                    <td>{r.phone || "—"}</td>
                    <td>{r.tags.join(", ")}</td>
                    <td>{r.problem ? <span className="text-danger">{r.problem}</span> : <span className="text-success">Ready</span>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {rows.length > 50 && <p className="muted-note">Showing the first 50 of {rows.length} rows.</p>}
          <TextField
            label="Where did these contacts opt in?"
            placeholder="e.g. Website newsletter form, March 2026"
            value={source}
            onChange={(e) => setSource(e.target.value)}
            hint="Saved on each contact as their consent source."
          />
          <Checkbox
            checked={confirmed}
            onChange={setConfirmed}
            label="I confirm these people agreed to receive WhatsApp messages from this business."
            description="Importing people without consent breaks WhatsApp policy and can get your number restricted."
          />
        </>
      )}

      {error && (
        <p className="alert alert-danger" role="alert">
          {error}
        </p>
      )}

      <div className="modal-footer">
        {rows && (
          <Button variant="ghost" onClick={() => setRows(null)} disabled={busy}>
            Choose another file
          </Button>
        )}
        <Button variant="ghost" onClick={onClose} disabled={busy}>
          Cancel
        </Button>
        {rows && (
          <Button variant="primary" loading={busy} disabled={!confirmed || valid === 0} onClick={runImport}>
            Import {valid} contact{valid === 1 ? "" : "s"}
          </Button>
        )}
      </div>
    </div>
  );
}
