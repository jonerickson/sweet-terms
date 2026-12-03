import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import CityLayout from './layouts/CityLayout';

void createInertiaApp({
    // Every page of the game is drawn over the one running city. The spikes bring canvases of their
    // own, and an error is shown bare. A page can still say otherwise with a `layout` of its own.
    layout: (name) => (name.startsWith('Spikes/') || name === 'Error' ? undefined : CityLayout),
    serverHead: true,
    progress: {
        color: '#F53003',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
