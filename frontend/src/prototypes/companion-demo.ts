import { createApp } from 'vue';
import CompanionDemo from './CompanionDemo.vue';
import '../style.css';
import { installTooltips } from '../tooltip';
const app = createApp(CompanionDemo);
installTooltips(app);
app.mount('#app');
