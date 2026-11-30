import type { ReactNode } from 'react';

import { usePage } from '../types/generated/react';

/** The frame around every page: the shared app name and any flashed toast. */
export default function Layout({ children }: { children: ReactNode }) {
    const { props, flash } = usePage();

    return (
        <div>
            <header>
                {props.app_name} · {props.users_count} users
            </header>
            {flash.toast && <p role="status">{flash.toast}</p>}
            {children}
        </div>
    );
}
