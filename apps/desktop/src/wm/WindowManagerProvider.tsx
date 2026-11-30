import { useReducer } from 'react';
import type { ReactNode } from 'react';
import { WmDispatchContext, WmStateContext } from './context';
import { initialWmState, wmReducer } from './reducer';

export function WindowManagerProvider({ children }: { children: ReactNode }) {
  const [state, dispatch] = useReducer(wmReducer, initialWmState);

  return (
    <WmStateContext.Provider value={state}>
      <WmDispatchContext.Provider value={dispatch}>
        {children}
      </WmDispatchContext.Provider>
    </WmStateContext.Provider>
  );
}
