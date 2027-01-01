// press loads the next page. add data-astro-prefetch="hover" to main nav links.
import { defineConfig } from 'astro/config';
import solid from '@astrojs/solid-js';

export default defineConfig({
  integrations: [solid()],
  prefetch: { prefetchAll: true, defaultStrategy: 'tap' },
});
