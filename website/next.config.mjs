import { createMDX } from 'fumadocs-mdx/next';

export default createMDX()({
  output: 'export',
  basePath: '/card-wizard',
  trailingSlash: true,
  images: { unoptimized: true },
});
