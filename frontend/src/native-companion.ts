import { createApp } from 'vue';
import NativeCompanion from './NativeCompanion.vue';
import { installTooltips } from './tooltip';
import './style.css';
const app = createApp(NativeCompanion);
installTooltips(app);
app.mount('#app');
