import { createRoot } from 'react-dom/client';
import { installBrowserErrorLogging } from '@/services/isos/logs';
import '@/styles/fonts.css';
import '@/styles/global.scss';

import { App } from './App';
import { initializePreferences } from './hooks/useNavigation';

// Load shared CJK font declarations separately from the initial app chunk.
void import('@fontsource/noto-sans-sc/400.css');
void import('@fontsource/noto-sans-sc/700.css');
void import('@fontsource/noto-serif-sc/400.css');
void import('@fontsource/noto-serif-sc/700.css');

installBrowserErrorLogging();
const initial = initializePreferences();
const root = document.getElementById('root');
if (!root) throw new Error('Missing IsOS root element.');
createRoot(root).render(<App initial={initial} />);
