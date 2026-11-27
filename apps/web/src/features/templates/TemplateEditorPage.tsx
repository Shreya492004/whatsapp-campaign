import { useMemo, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { useToast } from "../../components/common/Toast";
import { hasPermission } from "../../config/permissions";
import { errorMessage, useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { fillPlaceholders, resolveSource } from "../../services/audience";
import { contactsService } from "../../services/contactsService";
import { DEFAULT_AUTH, authContent, templateWarnings, validateTemplate } from "../../services/templateRules";
import { templatesService } from "../../services/templatesService";
import { whatsappService } from "../../services/whatsappService";
import type { Contact, CustomField } from "../../types/contacts";
import type { MessageTemplate, TemplateCategory, TemplateInput } from "../../types/templates";
import type { Actor } from "../../types/team";
import { ButtonsEditor } from "./components/ButtonsEditor";
import { AuthOptions } from "./components/builder/AuthOptions";
import { BodyEditor } from "./components/builder/BodyEditor";
import { HeaderEditor } from "./components/builder/HeaderEditor";
import { ReviewStep } from "./components/builder/ReviewStep";
import { SetupStep } from "./components/builder/SetupStep";
import { TemplateLibraryModal } from "./components/TemplateLibraryModal";
import { TemplatePreview } from "./components/TemplatePreview";
import { STATUS_META, variableSources } from "./templateMeta";
import "./templates.css";

const STEPS = ["Set up template", "Edit template", "Review and submit"] as const;

export function TemplateEditorPage({ actor }: { actor: Actor }) {
  const { templateId } = useParams();
  const resource = useResource(async () => {
    const [template, contacts] = await Promise.all([
      templateId ? templatesService.get(actor, templateId) : Promise.resolve(null),
      contactsService.list(actor).catch(() => null),
    ]);
    return { template, contacts };
  }, [actor, templateId]);

  return (
    <div className="module-page builder-page">
      <ResourceView resource={resource} loadingLabel="Loading template…">
        {({ template, contacts }) => (
          <Builder
            key={template?.id ?? "new"}
            actor={actor}
            template={template}
            contactList={contacts?.contacts ?? []}
            customFields={contacts?.customFields ?? []}
          />
        )}
      </ResourceView>
    </div>
  );
}

interface BuilderProps {
  actor: Actor;
  template: MessageTemplate | null;
  contactList: Contact[];
  customFields: CustomField[];
}

function initialInput(template: MessageTemplate | null, accountId: string): TemplateInput {
  if (template) {
    return {
      name: template.name,
      language: template.language,
      category: template.category,
      accountId: template.accountId,
      headerFormat: template.headerFormat,
      header: template.header,
      headerMediaName: template.headerMediaName,
      body: template.body,
      footer: template.footer,
      buttons: template.buttons,
      variables: template.variables,
      auth: template.auth,
    };
  }
  return {
    name: "",
    language: "en",
    category: "marketing",
    accountId,
    headerFormat: "none",
    header: "",
    headerMediaName: null,
    body: "",
    footer: "",
    buttons: [],
    variables: [],
    auth: null,
  };
}

function Builder({ actor, template, contactList, customFields }: BuilderProps) {
  const navigate = useNavigate();
  const toast = useToast();
  const run = useAction();
  const accounts = whatsappService.listSendingAccounts();
  const sources = variableSources(customFields, contactList);
  const defaultAccount = accounts.find((a) => a.isDefault)?.id ?? accounts[0]?.id ?? "";
  const [input, setInput] = useState<TemplateInput>(() => initialInput(template, defaultAccount));
  const [step, setStep] = useState(template ? 1 : 0);
  const [previewContactId, setPreviewContactId] = useState("sample");
  const [busy, setBusy] = useState<"save" | "submit" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [libraryOpen, setLibraryOpen] = useState(false);

  const editable = hasPermission(actor.role, "templates:manage") && (!template || ["draft", "rejected", "paused"].includes(template.status));
  const set = (patch: Partial<TemplateInput>) => setInput((i) => ({ ...i, ...patch }));

  /** What will actually be submitted: authentication text is generated from its options. */
  const effective: TemplateInput = useMemo(
    () => (input.category === "authentication" ? { ...input, ...authContent(input.auth ?? DEFAULT_AUTH), auth: input.auth ?? DEFAULT_AUTH } : input),
    [input],
  );
  const errors = validateTemplate(effective);
  const warnings = templateWarnings(effective);

  function changeCategory(category: TemplateCategory) {
    setInput((i) => {
      if (category === i.category) return i;
      if (category === "authentication") return { ...i, category, auth: i.auth ?? { ...DEFAULT_AUTH } };
      const fromAuth = i.category === "authentication";
      return {
        ...i,
        category,
        auth: null,
        // Authentication wording doesn't carry over; marketing-only buttons are dropped.
        body: fromAuth ? "" : i.body,
        footer: fromAuth ? "" : i.footer,
        variables: fromAuth ? [] : i.variables,
        buttons: fromAuth ? [] : i.buttons.filter((b) => category === "marketing" || (b.type !== "copy_code" && b.type !== "marketing_opt_out")),
      };
    });
  }

  function next() {
    setError(null);
    if (step === 0) {
      if (!input.name) return setError("Give the template a name.");
      if (!input.accountId) return setError("Connect a WhatsApp account before creating templates.");
    }
    setStep((s) => Math.min(STEPS.length - 1, s + 1));
  }

  async function save(kind: "save" | "submit") {
    setError(null);
    if (kind === "submit" && errors.length) {
      setStep(2);
      setError("Fix the problems listed under Checks before submitting.");
      return;
    }
    setBusy(kind);
    try {
      if (kind === "submit") {
        const t = await templatesService.submit(actor, effective, template?.id);
        toast(`${t.name} submitted to Meta for review.`);
        navigate("/app/templates");
      } else {
        const t = await templatesService.saveDraft(actor, effective, template?.id);
        toast("Draft saved.");
        if (!template) navigate(`/app/templates/${t.id}`, { replace: true });
      }
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(null);
    }
  }

  const previewContact = contactList.find((c) => c.id === previewContactId);
  const values = Object.fromEntries(
    effective.variables.map((v) => [v.index, previewContact && !v.source.startsWith("otp.") ? resolveSource(previewContact, v.source, v.sample) : v.sample]),
  );
  const status = template ? STATUS_META[template.status] : null;

  const preview = (
    <aside className="builder-preview">
      <div className="sticky stack">
        <div className="label-row">
          <span className="field-label">Template preview</span>
          {contactList.length > 0 && effective.category !== "authentication" && (
            <select className="field-select preview-select" aria-label="Preview with" value={previewContactId} onChange={(e) => setPreviewContactId(e.target.value)}>
              <option value="sample">Sample values</option>
              {contactList.slice(0, 15).map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          )}
        </div>
        <TemplatePreview
          headerFormat={effective.headerFormat}
          header={effective.header}
          headerMediaName={effective.headerMediaName}
          body={fillPlaceholders(effective.body, values)}
          footer={effective.footer}
          buttons={effective.buttons}
          businessName={accounts.find((a) => a.id === effective.accountId)?.displayName}
        />
      </div>
    </aside>
  );

  // Submitted or approved templates (or read-only roles) see a summary instead of the builder.
  if (!editable) {
    return (
      <>
        <PageHeader
          breadcrumbs={["Workspace", "Templates", input.name]}
          title={input.name}
          description="Templates in review or approved can't be edited. Duplicate one to make changes."
          actions={
            <>
              <Link className="btn btn-ghost btn-md" to="/app/templates">
                Back to templates
              </Link>
              {template && hasPermission(actor.role, "templates:manage") && (
                <Button
                  variant="primary"
                  onClick={async () => {
                    let id = "";
                    const ok = await run(async () => {
                      id = (await templatesService.duplicate(actor, template.id)).id;
                    }, "Duplicated as a draft.");
                    if (ok) navigate(`/app/templates/${id}`);
                  }}
                >
                  Duplicate
                </Button>
              )}
            </>
          }
        />
        {status && (
          <p className="status-line">
            Status: <Badge tone={status[0]}>{status[1]}</Badge>
            {template?.rejectionReason && <span className="text-danger"> {template.rejectionReason}</span>}
          </p>
        )}
        <div className="builder">
          <div className="panel">
            <ReviewStep input={effective} accounts={accounts} errors={[]} warnings={[]} />
          </div>
          {preview}
        </div>
      </>
    );
  }

  return (
    <>
      <PageHeader
        breadcrumbs={["Workspace", "Templates", template ? template.name : "Create template"]}
        title={template ? `Edit ${template.name}` : "Create template"}
        actions={
          <>
            {!template && editable && (
              <Button icon="file" onClick={() => setLibraryOpen(true)}>
                Browse template library
              </Button>
            )}
            <Link className="btn btn-ghost btn-md" to="/app/templates">
              Cancel
            </Link>
            <Button onClick={() => save("save")} loading={busy === "save"} disabled={busy !== null || !input.name}>
              Save draft
            </Button>
          </>
        }
      />

      {status && template?.rejectionReason && (
        <p className="status-line">
          <Badge tone={status[0]}>{status[1]}</Badge>
          <span className="text-danger"> {template.rejectionReason}</span>
        </p>
      )}

      <ol className="stepper" aria-label="Template steps">
        {STEPS.map((label, i) => (
          <li key={label} className={i === step ? "is-current" : i < step ? "is-done" : undefined} aria-current={i === step ? "step" : undefined}>
            <button
              type="button"
              disabled={i > step && !input.name}
              onClick={() => {
                setError(null);
                setStep(i);
              }}
            >
              <span className="stepper-num">{i + 1}</span>
              {label}
            </button>
          </li>
        ))}
      </ol>

      <div className="builder">
        <section className="panel builder-main" aria-label={STEPS[step]}>
          {step === 0 && <SetupStep input={input} accounts={accounts} onCategory={changeCategory} onChange={set} />}

          {step === 1 &&
            (input.category === "authentication" ? (
              <AuthOptions auth={input.auth ?? DEFAULT_AUTH} onChange={(auth) => set({ auth })} />
            ) : (
              <>
                <HeaderEditor input={input} onChange={set} />
                <BodyEditor input={input} sources={sources} onChange={set} />
                <ButtonsEditor buttons={input.buttons} category={input.category} disabled={false} onChange={(buttons) => set({ buttons })} />
              </>
            ))}

          {step === 2 && <ReviewStep input={effective} accounts={accounts} errors={errors} warnings={warnings} />}

          {error && (
            <p className="alert alert-danger" role="alert">
              {error}
            </p>
          )}

          <footer className="wizard-footer">
            <Button
              variant="ghost"
              icon="arrowLeft"
              disabled={step === 0 || busy !== null}
              onClick={() => {
                setError(null);
                setStep(step - 1);
              }}
            >
              Back
            </Button>
            {step < STEPS.length - 1 ? (
              <Button variant="primary" onClick={next}>
                Next
              </Button>
            ) : (
              <Button variant="primary" icon="send" loading={busy === "submit"} disabled={busy !== null} onClick={() => save("submit")}>
                Submit for review
              </Button>
            )}
          </footer>
        </section>
        {preview}
      </div>
      {!template && editable && (
        <TemplateLibraryModal
          open={libraryOpen}
          onClose={() => setLibraryOpen(false)}
          onCopy={async (starter) => {
            const copy = await templatesService.copyFromLibrary(actor, starter);
            toast(`"${starter.title}" copied as a draft. Review it, then submit to Meta.`);
            navigate(`/app/templates/${copy.id}`);
          }}
        />
      )}
    </>
  );
}
