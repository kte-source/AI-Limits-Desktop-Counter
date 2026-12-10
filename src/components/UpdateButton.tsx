import type { Model, Snapshot } from "../types";
import { en as strings } from "../locale/en";

/** Next to Refresh, only while a newer build exists. It glows softly; nothing happens until it is clicked. */
export function UpdateButton({ snapshot, model }: { snapshot: Snapshot; model: Model }) {
  const update = snapshot.update;
  if (!update?.available && !update?.busy) return null;
  const label = update.label ?? "";
  const title = update.busy
    ? strings.updateBusy
    : update.error
      ? strings.updateFailed(update.error)
      : update.kind === "source"
        ? strings.updateSource(label)
        : strings.update(label);
  return (
    <button
      className="icon-button update-button"
      type="button"
      aria-label={title}
      title={title}
      data-busy={update.busy ? "true" : "false"}
      data-failed={update.error && !update.busy ? "true" : "false"}
      disabled={update.busy}
      onClick={model.applyUpdate}
    >
      <span className="update-icon" aria-hidden="true">⇧</span>
    </button>
  );
}
