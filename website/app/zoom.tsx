'use client';

import { useRef, type ReactNode } from 'react';
import { ZoomIn, X } from 'lucide-react';

export function Zoom({ label, width, children }: { label: string; width: number; children: ReactNode }) {
  const dialog = useRef<HTMLDialogElement>(null);
  return (
    <>
      <button type="button" className="shot-preview" aria-label={'Enlarge screenshot. ' + label}
        onClick={() => dialog.current?.showModal()}>
        {children}
        <span><ZoomIn size={15} /> Enlarge</span>
      </button>
      <dialog ref={dialog} aria-label={label} onClick={e => {
        if (e.target === e.currentTarget) dialog.current?.close();
      }}>
        <div className="shot-heading">
          {label}
          <button type="button" aria-label="Close screenshot" onClick={() => dialog.current?.close()}><X /></button>
        </div>
        <div className="overflow-auto"><div style={{ width }}>{children}</div></div>
      </dialog>
    </>
  );
}
