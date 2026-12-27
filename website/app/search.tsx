'use client';

import { useStaticSearch } from 'fumadocs-core/search/client';
import {
  SearchDialog, SearchDialogOverlay, SearchDialogContent, SearchDialogHeader,
  SearchDialogInput, SearchDialogClose, SearchDialogList, SearchDialogIcon,
} from 'fumadocs-ui/components/dialog/search';
import type { SharedProps } from 'fumadocs-ui/contexts/search';

export default function Search(props: SharedProps) {
  const search = useStaticSearch({ from: '/card-wizard/search.json' });
  return (
    <SearchDialog {...search} {...props}>
      <SearchDialogOverlay />
      <SearchDialogContent>
        <SearchDialogHeader>
          <SearchDialogIcon />
          <SearchDialogInput />
          <SearchDialogClose />
        </SearchDialogHeader>
        <SearchDialogList />
      </SearchDialogContent>
    </SearchDialog>
  );
}
