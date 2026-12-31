import type { Strings } from "../locale/en";
import type { Snapshot } from "../types";

interface Props {
  snapshot: Snapshot;
  strings: Strings;
  className?: string;
}

/**
 * Compact badge shown only for non-`main` builds (`dev` and test branches), so the user
 * can always tell which test version is running in the bar, widget, or Settings.
 */
export function BranchBadge({ snapshot, strings, className }: Props) {
  const build = snapshot.build;
  const label = build?.testLabel;
  if (!label) return null;
  const kind = build.branch === "dev" ? "dev" : "branch";
  const title = strings.testBuildTitle(label, snapshot.versionLabel, build.commit ?? undefined);
  return (
    <span
      className={className ? `branch-tag ${className}` : "branch-tag"}
      data-kind={kind}
      title={title}
      aria-label={strings.testBuildLabel(label)}
    >
      {label}
    </span>
  );
}
