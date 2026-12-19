type StatusState = { status: string };
type ReadyOf<S extends StatusState> = Extract<S, { status: "ready" }>;

function isReady<S extends StatusState>(state: S): state is ReadyOf<S> {
  return state.status === "ready";
}

/**
 * State to set when an editor starts reading its file. A ready state of the
 * same source stays on screen while that source is read again, so a reload
 * after save or a Reload click does not blank the editor or reset its scroll.
 * Any other state (first load, another file) becomes `loading`.
 */
export function keepReadyWhileReloading<S extends StatusState>(previous: S, isSameSource: (ready: ReadyOf<S>) => boolean, loading: S): S {
  return isReady(previous) && isSameSource(previous) ? previous : loading;
}
