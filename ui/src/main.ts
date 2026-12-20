import '@xyflow/svelte/dist/style.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { connectHost } from './host';
import './theme.css';

const host = connectHost();
mount(App, { target: document.getElementById('app')!, props: { host } });
host.send({ type: 'ready' });
