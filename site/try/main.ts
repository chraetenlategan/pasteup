import { mount } from 'svelte'
import '../../src/shared/fonts'
import '../../src/app/app.css'
import App from '../../src/app/App.svelte'
import { demoBackend } from '../../src/app/demo'
import { start } from '../../src/app/store.svelte'

void start(demoBackend).then(() => mount(App, { target: document.getElementById('app')! }))
