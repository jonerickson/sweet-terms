import type { ReactNode } from 'react';

import CityLayout from '../../layouts/CityLayout';

export default function Show() {
    return (
        <p className="pointer-events-none absolute bottom-16 left-1/2 -translate-x-1/2 rounded-full bg-[#1B1530]/70 px-4 py-2 text-xs text-[#FFF6E9]/80 backdrop-blur">
            Drag to move · scroll to zoom · right-drag to turn · zoom in and pick a pin to see what is to let
        </p>
    );
}

Show.layout = (page: ReactNode) => <CityLayout>{page}</CityLayout>;
