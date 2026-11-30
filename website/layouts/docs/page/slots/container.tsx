"use client";

import type { ComponentProps } from "react";
import { useDocsPage } from "./..";
import { cn } from "../../../../lib/cn";

export function Container(props: ComponentProps<"article">) {
  const { full } = useDocsPage();

  return (
    <main
      className="grid [grid-area:main] justify-items-center"
      data-layout-main=""
    >
      <article
        data-layout-content=""
        data-full={full}
        {...props}
        id="nd-page"
        className={cn(
          "flex flex-col min-w-0 w-full max-w-[850px] px-5 py-8 gap-4 md:px-10 md:pt-12 xl:px-14 xl:pt-14",
          "md:in-data-[sidebar-collapsed=true]:pt-16 xl:in-data-[sidebar-collapsed=true]:pt-14",
          full && "max-w-[1168px]",
          props.className,
        )}
      >
        {props.children}
      </article>
    </main>
  );
}
