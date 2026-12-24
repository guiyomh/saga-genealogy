// The system's print dialog for a PDF, with its preview, the printer, the pages and the copies: `osascript -l JavaScript` runs it with the file as its argument.
ObjC.import('AppKit');
ObjC.import('Quartz');
function run(argv) {
  const app = $.NSApplication.sharedApplication;
  // Windows, but no icon in the Dock.
  app.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
  const file = $.NSURL.fileURLWithPath(argv[0]);
  const document = $.PDFDocument.alloc.initWithURL(file);
  if (document.isNil()) throw new Error('not a PDF');
  // The pages are made smaller when they do not fit the paper, and turned as they need.
  const operation = document.printOperationForPrintInfoScalingModeAutoRotate($.NSPrintInfo.sharedPrintInfo, $.kPDFPrintPageScaleDownToFit, true);
  if (operation.isNil()) throw new Error('cannot print');
  operation.jobTitle = file.URLByDeletingPathExtension.lastPathComponent;
  app.activateIgnoringOtherApps(true);
  operation.runOperation;
}
