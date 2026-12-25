import { defineConfig } from 'vitepress'

const github = 'https://github.com/tharcissentirandekura'

// What tharhosting does today. One group per module in `src/`.
const documentation = [
  {
    text: 'General',
    items: [
      { text: 'Overview', link: '/' },
      { text: 'Getting Started', link: '/getting-started' },
      { text: 'Architecture', link: '/architecture' },
      { text: 'Best Practices', link: '/best-practices' },
      { text: 'Environment Variables', link: '/env' },
      { text: 'Startup Code Reference', link: '/startup-reference' },
    ],
  },
  {
    text: 'Repositories',
    items: [
      { text: 'Source', link: `${github}/tharhosting` },
      { text: 'Example App', link: `${github}/hello-tharhosting` },
    ],
  },
  {
    text: 'Guides',
    items: [
      { text: 'Preparing an App', link: '/guides/preparing-an-app' },
      { text: 'Private Repositories', link: '/guides/private-repositories' },
      { text: 'Deploying on Push', link: '/guides/deploying-on-push' },
    ],
  },
  {
    text: 'api',
    items: [
      { text: 'Overview', link: '/api/' },
      { text: 'Apps', link: '/api/apps' },
      { text: 'Deployments', link: '/api/deployments' },
      { text: 'Jobs', link: '/api/jobs' },
      { text: 'GitHub Webhook', link: '/api/webhook' },
      { text: 'Code Reference', link: '/api/reference' },
    ],
  },
  {
    text: 'services',
    items: [
      { text: 'Overview', link: '/services/' },
      { text: 'Code Reference', link: '/services/reference' },
    ],
  },
  {
    text: 'worker',
    items: [
      { text: 'Overview', link: '/worker/' },
      { text: 'Deploy Steps', link: '/worker/deploy-steps' },
      { text: 'Failures and Restarts', link: '/worker/failures-and-restarts' },
      { text: 'Code Reference', link: '/worker/reference' },
    ],
  },
  {
    text: 'db',
    items: [
      { text: 'Overview', link: '/db/' },
      { text: 'Tables', link: '/db/tables' },
      { text: 'Migrations', link: '/db/migrations' },
      { text: 'Code Reference', link: '/db/reference' },
    ],
  },
  {
    text: 'domain',
    items: [
      { text: 'Overview', link: '/domain/' },
      { text: 'Code Reference', link: '/domain/reference' },
    ],
  },
  {
    text: 'tools',
    items: [
      { text: 'Overview', link: '/tools/' },
      { text: 'Git and GitHub', link: '/tools/git' },
      { text: 'Docker', link: '/tools/docker' },
      { text: 'Code Reference', link: '/tools/reference' },
    ],
  },
  {
    text: 'storage',
    items: [
      { text: 'Overview', link: '/storage/' },
      { text: 'Code Reference', link: '/storage/reference' },
    ],
  },
]

// What is being worked on or considered. Kept apart from the documentation.
const planning = [
  {
    text: 'Planning',
    items: [
      { text: 'Overview', link: '/planning' },
      { text: 'Dec 12 Architecture Review', link: '/dec-12-review' },
    ],
  },
  {
    text: 'Next Features',
    items: [
      { text: 'Overview', link: '/next-features/' },
      { text: 'F. Job queue', link: '/next-features/job-queue' },
      { text: 'A. Health check', link: '/next-features/health-check' },
      { text: 'B. Rollback', link: '/next-features/rollback' },
      { text: 'C. Image cleanup', link: '/next-features/image-cleanup' },
      { text: 'D. Resource limits', link: '/next-features/resource-limits' },
      { text: 'E. Secrets at rest', link: '/next-features/secrets' },
    ],
  },
]

export default defineConfig({
  title: 'tharhosting Documentation',
  titleTemplate: ':title | tharhosting Documentation',
  description: 'Guide and reference for tharhosting, a self-hosted PaaS in Rust',
  themeConfig: {
    search: { provider: 'local' },
    outline: [2, 3],
    nav: [
      { text: 'Documentation', link: '/' },
      {
        text: 'Planning',
        link: '/planning',
        activeMatch: '^/(planning|dec-12-review|next-features/)',
      },
    ],
    socialLinks: [{ icon: 'github', link: `${github}/tharhosting` }],
    sidebar: {
      '/planning': planning,
      '/dec-12-review': planning,
      '/next-features/': planning,
      '/': documentation,
    },
  },
})
