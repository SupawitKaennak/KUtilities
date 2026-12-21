export function PanelFeedback({message,error}:{message:string;error:string}){
 return <>{message&&<p className="feedback success">{message}</p>}{error&&<p className="feedback error" role="alert">{error}</p>}</>;
}
