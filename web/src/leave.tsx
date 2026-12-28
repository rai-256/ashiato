// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { createContext, useCallback, useContext, useRef } from "react";

export type LeaveAction = () => void;
export type LeaveGuard = (action: LeaveAction) => void;

type LeaveContextValue = {
  requestLeave: (action: LeaveAction) => void;
  registerLeaveGuard: (guard: LeaveGuard) => () => void;
};

const LeaveContext = createContext<LeaveContextValue | null>(null);

export function LeaveProvider({ children }: { children: React.ReactNode }): React.ReactElement {
  const guard = useRef<LeaveGuard | null>(null);
  const registerLeaveGuard = useCallback((next: LeaveGuard): (() => void) => {
    guard.current = next;
    return () => {
      if (guard.current === next) guard.current = null;
    };
  }, []);
  const requestLeave = useCallback((action: LeaveAction): void => {
    if (guard.current === null) action();
    else guard.current(action);
  }, []);
  return <LeaveContext.Provider value={{ requestLeave, registerLeaveGuard }}>{children}</LeaveContext.Provider>;
}

export function useLeave(): LeaveContextValue {
  const value = useContext(LeaveContext);
  if (value === null) {
    return { requestLeave: (action) => action(), registerLeaveGuard: () => () => undefined };
  }
  return value;
}
