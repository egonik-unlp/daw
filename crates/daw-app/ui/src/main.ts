import { mount } from 'svelte';

import App from './App.svelte';
import './app.css';

async function start() {
  // A stand-in for the Rust side, to work on the interface in a plain browser. Never in a build.
  if (import.meta.env.MODE === 'mock') {
    const { installMock } = await import('./lib/mock');
    installMock();
  }
  mount(App, { target: document.getElementById('app')! });
  if (import.meta.env.MODE === 'selftest') {
    const { runSelftest } = await import('./lib/selftest');
    runSelftest();
  }
}

start();
