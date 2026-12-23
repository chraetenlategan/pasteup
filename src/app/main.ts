import { mount } from 'svelte'
import '../shared/fonts'
import './app.css'
import App from './App.svelte'
import { start } from './store.svelte'
import { tauriBackend } from './tauri'

void start(tauriBackend).then(() => mount(App, { target: document.getElementById('app')! }))
