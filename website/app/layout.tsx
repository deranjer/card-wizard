import './style.css';
import { RootProvider } from 'fumadocs-ui/provider/next';
import { DocsLayout } from 'fumadocs-ui/layouts/docs';
import { Layers } from 'lucide-react';
import { source } from '../source';
import Search from './search';

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" suppressHydrationWarning>
      <body className="flex min-h-screen flex-col">
        <RootProvider search={{ SearchDialog: Search }}>
          <DocsLayout
            tree={source.pageTree}
            nav={{ title: <><Layers className="text-fd-primary" /> Card Wizard Studio</> }}
            githubUrl="https://github.com/deranjer/card-wizard"
            links={[{ text: 'Download Studio', url: 'https://github.com/deranjer/card-wizard/releases/latest' }]}
          >
            {children}
          </DocsLayout>
        </RootProvider>
      </body>
    </html>
  );
}
