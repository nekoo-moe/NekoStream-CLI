import { createApp } from 'vue'
import App from './App.vue'
import { registerDirectives } from './lib/reveal'
import './style.css'

const app = createApp(App)
registerDirectives(app)
app.mount('#app')

