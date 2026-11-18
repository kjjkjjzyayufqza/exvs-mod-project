import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";

export type NavigationGuardCopy = {
  title: string;
  description: string;
  stayLabel: string;
  discardLabel: string;
  discardDisabled?: boolean;
  onDiscard?: () => void;
};

function activeNavigationGuard(guards: ReadonlyMap<symbol, NavigationGuardCopy>) {
  const values = [...guards.values()];
  return values.find((guard) => guard.discardDisabled) ?? values.at(-1);
}

type NavigationGuardContextValue = {
  setGuard: (guard: NavigationGuardCopy | null, owner?: symbol) => void;
  requestNavigation: (proceed: () => void) => void;
};

const NavigationGuardContext = createContext<NavigationGuardContextValue | null>(null);

export function NavigationGuardProvider({ children }: { children: ReactNode }) {
  const guardsRef = useRef(new Map<symbol, NavigationGuardCopy>());
  const legacyOwner = useRef(Symbol("navigation-guard"));
  const [dialog, setDialog] = useState<{ guard: NavigationGuardCopy; proceed: () => void } | null>(null);

  const setGuard = useCallback((guard: NavigationGuardCopy | null, owner = legacyOwner.current) => {
    guardsRef.current.delete(owner);
    if (guard) guardsRef.current.set(owner, guard);
    const active = activeNavigationGuard(guardsRef.current);
    setDialog((pending) => !pending || !active ? null : pending.guard === active ? pending : { ...pending, guard: active });
  }, []);

  const requestNavigation = useCallback((proceed: () => void) => {
    const guard = activeNavigationGuard(guardsRef.current);
    if (!guard) {
      proceed();
      return;
    }
    setDialog({ guard, proceed });
  }, []);

  const contextValue = useMemo(() => ({ setGuard, requestNavigation }), [setGuard, requestNavigation]);

  function closeDialog() {
    setDialog(null);
  }

  function confirmDiscard() {
    const guard = activeNavigationGuard(guardsRef.current);
    if (guard?.discardDisabled) return false;
    guard?.onDiscard?.();
    const pending = dialog?.proceed;
    setDialog(null);
    pending?.();
    return true;
  }

  return (
    <NavigationGuardContext.Provider value={contextValue}>
      {children}
      <AlertDialog open={dialog !== null} onOpenChange={(open) => { if (!open) closeDialog(); }}>
        <AlertDialogContent showCloseButton>
          <AlertDialogHeader>
            <AlertDialogTitle>{dialog?.guard.title}</AlertDialogTitle>
            <AlertDialogDescription>{dialog?.guard.description}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel type="button" onClick={closeDialog}>{dialog?.guard.stayLabel}</AlertDialogCancel>
            <AlertDialogAction type="button" disabled={Boolean(dialog?.guard.discardDisabled)} onClick={(event) => { if (!confirmDiscard()) event.preventDefault(); }}>{dialog?.guard.discardLabel}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </NavigationGuardContext.Provider>
  );
}

export function useNavigationGuardRegistration(guard: NavigationGuardCopy | null) {
  const ctx = useContext(NavigationGuardContext);
  const owner = useRef(Symbol("editor-navigation-guard"));
  useEffect(() => {
    if (!ctx) return;
    ctx.setGuard(guard, owner.current);
  }, [ctx, guard]);
  useEffect(() => {
    const registeredOwner = owner.current;
    return () => ctx?.setGuard(null, registeredOwner);
  }, [ctx]);
}

export function useNavigationGuard() {
  const ctx = useContext(NavigationGuardContext);
  if (!ctx) {
    throw new Error("useNavigationGuard must be used within NavigationGuardProvider");
  }
  return ctx;
}
