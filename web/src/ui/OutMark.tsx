export function OutMark(props: { count: number }) {
  return (
    <span class="out-mark" data-count={props.count}>
      <svg viewBox="0 0 12 12" aria-hidden="true">
        <path d="M6 1L11 6L6 11L1 6zM6 3.4V6.6M6 8v.4" />
      </svg>
      {props.count}
    </span>
  );
}
